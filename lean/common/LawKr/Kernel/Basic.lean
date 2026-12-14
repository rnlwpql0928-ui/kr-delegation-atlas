/-!
# 핵심: 조문, 자리, 참조

넓이 층의 모든 생성 모듈은 이 정의 위에 선다. 꼴은 `lexifina/lean-us-law`(CC0-1.0)의
`UsLaw/Kernel/Basic.lean`을 따르고, 한국 법령의 조·항·호·목에 맞게 고쳤다.

- 조 하나가 `Sec` 하나다. `id`는 넓이 층 노드 id(`KR:{const|act|decree|rule}:{법령ID}:{시행일}#{조}[_{가지}]`),
  `key`는 그 법령 안에서의 조 이름(`172`, `173_2`)이다.
- 조 아래 자리(항·호·목·세목)는 표시 경로 하나다. `"1"`은 제1항, `"1/2"`는 제1항제2호, `"1/2/3"`은 제1항제2호다목
  (목은 가=1, 나=2 … 순번), `"0/2"`는 항이 없는 조의 제2호다. 호 「3의2.」는 `"1/3_2"`처럼 쓴다.
- 같은 표시가 한 조 안에 두 번 있으면 목록에 두 번 들어간다(번호 결함의 근거가 된다).

정리가 보장하는 것과 보장하지 않는 것:
- `Ref.ok` 정리: 원문에서 읽은 참조 하나하나가, 생성된 구조 안에서 있고 시행 중인 자리를 가리킨다.
  실패하는 참조는 이 목록에 없다. 그것은 `Fault`이고 따로 증명서를 가진다.
- 구조는 법제처 웹 화면에 인쇄된 표시에서 읽은 것이다. 정리는 「읽은 구조에 대한 성질」이고, 파서가 글을 옳게
  읽었다는 증명이 아니다. 결함마다 원문을 인용해 사람이 확인할 수 있게 한다.

자리(`Loc`)는 조 목록에서의 위치를 함께 가져서, 커널은 찾기 대신 그 위치 하나만 본다(`Loc.valid_has`,
`Loc.inForce_live`가 위치 확인이 찾기를 함의함을 보인다).
-/

namespace LawKr

/-- 자리의 상태: 시행 중, 삭제됨, 옮겨짐(「[종전 제N조는 제M조로 이동]」만 남은 빈 자리), 아직 시행되지 않음(시행일이
뒤인 개정), 모름. 시행 중이 아닌 자리를 가리키는 참조는 건전하지 않다. -/
inductive Status where
  | inForce | deleted | moved | notYet | unknown
  deriving DecidableEq, Repr, Inhabited

/-- 조 하나: 노드 id, 법령 안 조 이름, 상태, 그 아래 모든 자리(표시 경로와 상태).
상태가 시행 중이 아닌 조 아래 자리는 시행 중으로 세지 않는다(`live`). -/
structure Sec where
  id : String
  key : String
  status : Status
  subs : List (String × Status)
  deriving Repr, Inhabited

namespace Sec

/-- 자리 `path`가 있다(`""`은 조 자신). -/
def has (s : Sec) (path : String) : Bool :=
  path == "" || s.subs.any (fun x => x.1 == path)

/-- 자리 `path`가 있고 시행 중이다. -/
def live (s : Sec) (path : String) : Bool :=
  s.status == .inForce && (path == "" || s.subs.any (fun x => x.1 == path && x.2 == .inForce))

/-- 표시 경로 `path`를 가진 자리 수(둘이면 같은 표시가 두 번). -/
def count (s : Sec) (path : String) : Nat :=
  (s.subs.filter (fun x => x.1 == path)).length

theorem live_has {s : Sec} {p : String} (h : s.live p = true) : s.has p = true := by
  unfold live at h
  unfold has
  simp only [Bool.and_eq_true, Bool.or_eq_true, beq_iff_eq, List.any_eq_true] at h ⊢
  obtain ⟨_, h | ⟨x, hx, hx2⟩⟩ := h
  · exact Or.inl h
  · exact Or.inr ⟨x, hx, hx2.1⟩

end Sec

/-- `i`번째(0부터) 항목. -/
def nth : List (String × Status) → Nat → Option (String × Status)
  | [], _ => none
  | x :: _, 0 => some x
  | _ :: xs, n + 1 => nth xs n

theorem nth_mem : ∀ (l : List (String × Status)) (i : Nat) (x : String × Status), nth l i = some x → x ∈ l
  | [], _, _, h => by simp [nth] at h
  | y :: ys, 0, x, h => by
      simp only [nth, Option.some.injEq] at h
      subst h
      exact List.mem_cons.2 (Or.inl rfl)
  | y :: ys, i + 1, x, h => by
      simp only [nth] at h
      exact List.mem_cons.2 (Or.inr (nth_mem ys i x h))

/-- 법령 안의 자리: 조, 표시 경로(`""`은 조 자신), 그 경로가 조 목록에서 몇 번째인지(조 자신이면 `none`). -/
structure Loc where
  sec : Sec
  path : String
  idx : Option Nat
  deriving Repr, Inhabited

namespace Loc

/-- 자리가 있다: 조 자신이거나, 그 위치에 그 경로가 있다. -/
def valid (l : Loc) : Bool :=
  match l.idx with
  | none => l.path == ""
  | some i =>
    match nth l.sec.subs i with
    | some x => x.1 == l.path
    | none => false

/-- 자리가 있고 시행 중이다. -/
def inForce (l : Loc) : Bool :=
  l.sec.status == .inForce &&
  match l.idx with
  | none => l.path == ""
  | some i =>
    match nth l.sec.subs i with
    | some x => x.1 == l.path && x.2 == .inForce
    | none => false

theorem valid_has {l : Loc} (h : l.valid = true) : l.sec.has l.path = true := by
  obtain ⟨s, p, i⟩ := l
  cases i with
  | none =>
    simp only [valid, beq_iff_eq] at h
    simp [Sec.has, h]
  | some i =>
    simp only [valid] at h
    cases hx : nth s.subs i with
    | none => simp [hx] at h
    | some x =>
      simp only [hx, beq_iff_eq] at h
      simp only [Sec.has, Bool.or_eq_true, List.any_eq_true, beq_iff_eq]
      exact Or.inr ⟨x, nth_mem _ _ _ hx, h⟩

theorem inForce_live {l : Loc} (h : l.inForce = true) : l.sec.live l.path = true := by
  obtain ⟨s, p, i⟩ := l
  simp only [inForce, Bool.and_eq_true] at h
  obtain ⟨hs, h⟩ := h
  cases i with
  | none =>
    simp only [beq_iff_eq] at h
    simp only [Sec.live, Bool.and_eq_true, Bool.or_eq_true, beq_iff_eq] at hs ⊢
    exact ⟨hs, Or.inl h⟩
  | some i =>
    cases hx : nth s.subs i with
    | none => simp [hx] at h
    | some x =>
      simp only [hx, Bool.and_eq_true, beq_iff_eq] at h
      simp only [Sec.live, Bool.and_eq_true, Bool.or_eq_true, List.any_eq_true, beq_iff_eq] at hs ⊢
      exact ⟨hs, Or.inr ⟨x, nth_mem _ _ _ hx, h⟩⟩

end Loc

/-- 참조 종류: 같은 법령 안, 다른 법령, 위임(대통령령·총리령·부령으로 정함), 준용. -/
inductive RefKind where
  | internal | external | delegation | junyong
  deriving DecidableEq, Repr, Inhabited

/-- `src`의 글에서 읽은 `dst`로의 참조. -/
structure Ref where
  src : Loc
  dst : Loc
  kind : RefKind := .internal
  deriving Repr, Inhabited

/-- 참조가 건전하다: 가리키는 쪽 자리가 있고, 가리켜진 자리가 있고 시행 중이다. -/
def Ref.ok (r : Ref) : Bool := r.src.valid && r.dst.inForce

theorem Ref.ok_sound {r : Ref} (h : r.ok = true) :
    r.src.sec.has r.src.path = true ∧ r.dst.sec.live r.dst.path = true := by
  simp only [Ref.ok, Bool.and_eq_true] at h
  exact ⟨Loc.valid_has h.1, Loc.inForce_live h.2⟩

theorem Ref.all_sound {rs : List Ref} (h : rs.all Ref.ok = true) :
    ∀ r ∈ rs, r.src.sec.has r.src.path = true ∧ r.dst.sec.live r.dst.path = true := by
  intro r hr
  exact Ref.ok_sound (List.all_eq_true.1 h r hr)

/-- 법령 하나의 조 이름 목록(구조 모듈과 생성기가 같이 만든다). -/
structure Law where
  id : String
  arts : List String
  deriving Repr, Inhabited

/-- 이 법령에 조 `key`가 없다. -/
def Law.lacks (l : Law) (key : String) : Bool := !l.arts.contains key

/-- 이 법령에 조 `key`가 있다. -/
def Law.holds (l : Law) (key : String) : Bool := l.arts.contains key

/-- 조 목록이 구조 모듈의 조들과 같은 차례로 같은 이름이다(생성 모듈마다 `rfl`·`decide`로 확인). -/
def Law.matches (l : Law) (secs : List Sec) : Bool := l.arts == secs.map Sec.key

end LawKr
