/-!
# 구간 표: 원문 비교말 → 구간 → 빈틈·겹침 검사

별표의 금액·면적 칸은 「5천만원 이상 2억원 미만」처럼 수와 비교말(이상·초과·이하·미만)을 이어 쓴다.
이 모듈은 칸 하나를 **원문에 적힌 비교말 그대로** 적은 목록(`Cond`)으로 받고, 그것을 반열린 구간으로 바꾼 뒤,
구간 목록이 자연수 전체를 빈틈·겹침 없이 나누는지(`tiles`)를 계산한다.

- 칸을 손으로 `[lo, hi)`로 고쳐 적지 않는다. 고쳐 적으면 원문의 빈틈·겹침이 지워진다. 그래서 바꾸기는
  `Cond.toIval`이 하고, 그 바꾸기가 원문 비교말의 뜻과 같다는 것을 `Cond.toIval_mem`이 증명한다.
- `Cond.tiles_exactly_one`: 표의 칸 목록이 `tiles`를 통과하면 모든 수 `x`에 대해 그 수를 담는 칸이 정확히
  하나다(격자 몇 점이 아니라 모든 자연수).
- `tiles`가 거짓이면 빈틈이나 겹침이 있다. 그 자리는 표 모듈이 반례 수 하나를 `decide`로 보여 불일치 후보로 낸다.
-/

namespace Housing

/-- 원문 비교말. 이상 = `ge`, 초과 = `gt`, 이하 = `le`, 미만 = `lt`. -/
inductive Cmp where
  | ge
  | gt
  | le
  | lt
  deriving DecidableEq, Repr

/-- 값 `x`가 문턱 `t`를 비교말 `c`로 만족한다. -/
def Cmp.holds : Cmp → Nat → Nat → Bool
  | .ge, t, x => decide (t ≤ x)
  | .gt, t, x => decide (t < x)
  | .le, t, x => decide (x ≤ t)
  | .lt, t, x => decide (x < t)

/-- 표의 한 칸 조건: 원문에 적힌 비교말과 수를 적힌 순서대로.
「5천만원 이상 2억원 미만」은 `[(.ge, 50000000), (.lt, 200000000)]`이다. -/
abbrev Cond := List (Cmp × Nat)

/-- 칸 조건을 모두 만족한다. -/
def Cond.holds (c : Cond) (x : Nat) : Bool := c.all (fun p => p.1.holds p.2 x)

/-- 반열린 구간 `[lo, hi)`. `hi = none`이면 위가 열려 있다. -/
structure Ival where
  lo : Nat
  hi : Option Nat
  deriving DecidableEq, Repr

/-- 위 끝 아래에 있다(`none`은 늘 참). -/
def Ival.below (i : Ival) (x : Nat) : Bool :=
  match i.hi with
  | none => true
  | some h => decide (x < h)

/-- `x`가 구간 안에 있다. -/
def Ival.mem (i : Ival) (x : Nat) : Bool := decide (i.lo ≤ x) && i.below x

/-- 비교말 하나를 구간으로. -/
def Cmp.toIval : Cmp → Nat → Ival
  | .ge, t => ⟨t, none⟩
  | .gt, t => ⟨t + 1, none⟩
  | .le, t => ⟨0, some (t + 1)⟩
  | .lt, t => ⟨0, some t⟩

theorem Cmp.toIval_mem (c : Cmp) (t x : Nat) : (c.toIval t).mem x = c.holds t x := by
  cases c <;>
    dsimp only [Cmp.toIval, Ival.mem, Ival.below, Cmp.holds] <;>
    rw [Bool.eq_iff_iff] <;>
    simp only [Bool.and_true, Bool.and_eq_true, decide_eq_true_eq]
  · exact ⟨fun h => by omega, fun h => by omega⟩
  · exact ⟨fun h => by omega, fun h => ⟨Nat.zero_le x, by omega⟩⟩
  · exact ⟨fun h => h.2, fun h => ⟨Nat.zero_le x, h⟩⟩

/-- 위 끝 둘 가운데 작은 것(`none`은 끝없음). -/
def minHi : Option Nat → Option Nat → Option Nat
  | none, b => b
  | some a, none => some a
  | some a, some b => some (min a b)

/-- 두 구간의 겹친 부분. -/
def Ival.inter (i j : Ival) : Ival := ⟨max i.lo j.lo, minHi i.hi j.hi⟩

theorem max_le_iff' (a b x : Nat) : max a b ≤ x ↔ a ≤ x ∧ b ≤ x :=
  ⟨fun h => ⟨by omega, by omega⟩, fun h => by obtain ⟨h1, h2⟩ := h; omega⟩

theorem lt_min_iff' (a b x : Nat) : x < min a b ↔ x < a ∧ x < b :=
  ⟨fun h => ⟨by omega, by omega⟩, fun h => by obtain ⟨h1, h2⟩ := h; omega⟩

theorem Ival.below_inter (i j : Ival) (x : Nat) : (i.inter j).below x = (i.below x && j.below x) := by
  obtain ⟨a, ha⟩ := i
  obtain ⟨b, hb⟩ := j
  cases ha <;> cases hb <;> simp only [Ival.inter, Ival.below, minHi, Bool.true_and, Bool.and_true]
  rename_i p q
  rw [Bool.eq_iff_iff]
  simp only [Bool.and_eq_true, decide_eq_true_eq]
  exact lt_min_iff' p q x

theorem Ival.inter_mem (i j : Ival) (x : Nat) : (i.inter j).mem x = (i.mem x && j.mem x) := by
  have hb := Ival.below_inter i j x
  have hl : decide ((i.inter j).lo ≤ x) = (decide (i.lo ≤ x) && decide (j.lo ≤ x)) := by
    rw [Bool.eq_iff_iff, Bool.and_eq_true, decide_eq_true_eq, decide_eq_true_eq, decide_eq_true_eq]
    exact max_le_iff' i.lo j.lo x
  unfold Ival.mem
  rw [hl, hb]
  generalize decide (i.lo ≤ x) = A
  generalize decide (j.lo ≤ x) = B
  generalize i.below x = C
  generalize j.below x = D
  cases A <;> cases B <;> cases C <;> cases D <;> rfl

/-- 칸 조건 전체를 구간 하나로(조건이 없으면 자연수 전체). -/
def Cond.toIval : Cond → Ival
  | [] => ⟨0, none⟩
  | (c, t) :: rest => (c.toIval t).inter (Cond.toIval rest)

theorem Cond.toIval_mem (l : Cond) (x : Nat) : (Cond.toIval l).mem x = Cond.holds l x := by
  induction l with
  | nil => simp [Cond.toIval, Ival.mem, Ival.below, Cond.holds]
  | cons p rest ih =>
    obtain ⟨c, t⟩ := p
    simp only [Cond.toIval]
    rw [Ival.inter_mem, Cmp.toIval_mem, ih]
    simp [Cond.holds, List.all_cons]

/-- `s`부터 구간들이 빈틈 없이 이어지고 마지막 구간은 위가 열려 있다. 구간마다 비어 있지 않다. -/
def chainFrom : Nat → List Ival → Bool
  | _, [] => false
  | s, [i] => i.lo == s && i.hi == none
  | s, i :: j :: rest => i.lo == s && i.hi == some j.lo && decide (s < j.lo) && chainFrom j.lo (j :: rest)

/-- 구간 목록이 0부터 자연수 전체를 빈틈·겹침 없이 차례대로 나눈다. -/
def tiles (l : List Ival) : Bool := chainFrom 0 l

theorem chainFrom_lo : ∀ (s : Nat) (l : List Ival), chainFrom s l = true → ∀ i ∈ l, s ≤ i.lo
  | _, [], h, _, _ => by simp [chainFrom] at h
  | s, [i], h, k, hk => by
    simp only [chainFrom, Bool.and_eq_true, beq_iff_eq] at h
    obtain ⟨h1, _⟩ := h
    rw [List.mem_singleton] at hk
    rw [hk]
    omega
  | s, i :: j :: rest, h, k, hk => by
    simp only [chainFrom, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq] at h
    obtain ⟨⟨⟨h1, _⟩, h3⟩, h4⟩ := h
    have ih := chainFrom_lo j.lo (j :: rest) h4
    rcases List.mem_cons.1 hk with hk | hk
    · rw [hk]
      omega
    · have := ih k hk
      omega

theorem filter_below (l : List Ival) (x : Nat) (h : ∀ i ∈ l, x < i.lo) :
    l.filter (fun i => i.mem x) = [] := by
  rw [List.filter_eq_nil_iff]
  intro i hi
  have hlt := h i hi
  simp only [Ival.mem, Bool.and_eq_true, decide_eq_true_eq, not_and]
  intro hle
  exact absurd hle (Nat.not_le.mpr hlt)

theorem chainFrom_one : ∀ (s : Nat) (l : List Ival), chainFrom s l = true →
    ∀ x, s ≤ x → (l.filter (fun i => i.mem x)).length = 1
  | _, [], h, _, _ => by simp [chainFrom] at h
  | s, [i], h, x, hx => by
    simp only [chainFrom, Bool.and_eq_true, beq_iff_eq] at h
    obtain ⟨h1, h2⟩ := h
    have hm : i.mem x = true := by
      simp only [Ival.mem, Ival.below, h2, Bool.and_true, decide_eq_true_eq]
      omega
    rw [List.filter_cons]
    simp [hm]
  | s, i :: j :: rest, h, x, hx => by
    simp only [chainFrom, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq] at h
    obtain ⟨⟨⟨h1, h2⟩, h3⟩, h4⟩ := h
    by_cases hlt : x < j.lo
    · have hm : i.mem x = true := by
        simp only [Ival.mem, Ival.below, h2, Bool.and_eq_true, decide_eq_true_eq]
        omega
      have hrest : (j :: rest).filter (fun i => i.mem x) = [] := by
        apply filter_below
        intro k hk
        have := chainFrom_lo j.lo (j :: rest) h4 k hk
        omega
      rw [List.filter_cons]
      simp [hm, hrest]
    · have hm : i.mem x = false := by
        simp only [Ival.mem, Ival.below, h2]
        rw [decide_eq_false hlt, Bool.and_false]
      have ih := chainFrom_one j.lo (j :: rest) h4 x (by omega)
      rw [List.filter_cons]
      simp [hm, ih]

/-- 나눔이 맞으면 모든 수가 정확히 한 구간에 든다. -/
theorem tiles_exactly_one (l : List Ival) (h : tiles l = true) (x : Nat) :
    (l.filter (fun i => i.mem x)).length = 1 :=
  chainFrom_one 0 l h x (Nat.zero_le x)

/-- 표 칸 목록(원문 비교말 그대로)이 자연수 전체를 빈틈·겹침 없이 나눈다. -/
def Cond.tiles (rows : List Cond) : Bool := _root_.Housing.tiles (rows.map Cond.toIval)

/-- 핵심 정리: `Cond.tiles rows = true`이면 모든 수 `x`에서 원문 조건을 만족하는 칸이 정확히 하나다. -/
theorem Cond.tiles_exactly_one (rows : List Cond) (h : Cond.tiles rows = true) (x : Nat) :
    (rows.filter (fun c => Cond.holds c x)).length = 1 := by
  have e := _root_.Housing.tiles_exactly_one (rows.map Cond.toIval) h x
  rw [List.filter_map, List.length_map] at e
  have hf : ((fun i : Ival => i.mem x) ∘ Cond.toIval) = (fun c => Cond.holds c x) := by
    funext c
    simp only [Function.comp_apply, Cond.toIval_mem]
  rw [hf] at e
  exact e

/-- 칸 수 `x`를 담는 칸의 개수(반례 보이기용). 0이면 빈틈, 2 이상이면 겹침. -/
def Cond.hits (rows : List Cond) (x : Nat) : Nat := (rows.filter (fun c => Cond.holds c x)).length

/-- 문턱 `s`부터 시작하는 표(「100세대 이상 …」처럼 아래가 비어 있는 것이 원문인 표): `s` 이상의 모든 수를
빈틈·겹침 없이 나눈다. 위가 막힌 표는 생성기가 「그 밖」 칸 `[(.ge, e)]`을 덧붙여 부른다(`docs/housing.md`). -/
def Cond.tilesFrom (s : Nat) (rows : List Cond) : Bool := chainFrom s (rows.map Cond.toIval)

/-- `Cond.tilesFrom s rows = true`이면 `s` 이상의 모든 수에서 원문 조건을 만족하는 칸이 정확히 하나다. -/
theorem Cond.tilesFrom_exactly_one (s : Nat) (rows : List Cond) (h : Cond.tilesFrom s rows = true)
    (x : Nat) (hx : s ≤ x) : (rows.filter (fun c => Cond.holds c x)).length = 1 := by
  have e := _root_.Housing.chainFrom_one s (rows.map Cond.toIval) h x hx
  rw [List.filter_map, List.length_map] at e
  have hf : ((fun i : Ival => i.mem x) ∘ Cond.toIval) = (fun c => Cond.holds c x) := by
    funext c
    simp only [Function.comp_apply, Cond.toIval_mem]
  rw [hf] at e
  exact e

end Housing
