import BldFire.Core.Cmp

/-!
# 조건식과 대표값 — 결정표를 모든 경우에 대해 따지는 엔진

별표의 칸 하나는 「연면적 1천㎡ 이상」「지하층·무창층으로서 바닥면적이 600㎡ 이상인 층이 있는 것」
「1)에 해당하지 않는」처럼 문턱·입력 사실·그리고·또는·아님으로 된 조건이다(`Cond`).

- 잣대(`m`)는 번호다. 표마다 번호와 원문 말(연면적, 해당 용도로 쓰는 바닥면적의 합계, 층수 …)의 대응을
  따로 둔다. 원문 말이 다르면 같은 수라도 다른 잣대로 둔다(연면적 ≠ 바닥면적의 합계).
- 입력 칸(`flag`)은 원문만으로 정해지지 않는 사실(「입원실이 있는」「창살이 설치된」)이다.
- 「1)에 해당하지 않는」은 `not`으로 그 칸의 조건을 그대로 부정해 둔다(겹침을 지어내지 않으려고).

핵심 정리 `checkAll_sound`: 조건 목록 `cs`의 값만으로 정해지는 성질 `q`가, 잣대마다 문턱 `t`와 `t+1`과 `0`으로
만든 유한한 대표값 묶음(`allEnvs`)에서 모두 참이면, 모든 경우(모든 자연수 값·모든 입력 칸)에서 참이다.
그래서 「빠진 칸 없음」「겹침 없음」「두 표의 분류가 같다」 같은 ∀ 명제를 `decide` 한 번으로 증명한다.
대표값에서 거짓이 나오면 그 대표값이 곧 반례(불일치 후보의 증거)다.
-/

namespace BldFire

/-- 문턱 하나: 잣대 번호 `m`의 값이 비교 `c`로 문턱 `t`를 만족한다. -/
structure Atom where
  m : Nat
  c : Cmp
  t : Nat
  deriving DecidableEq, Repr, Inhabited

/-- 조건식. -/
inductive Cond where
  | atom (a : Atom)
  | flag (i : Nat)
  | and (p q : Cond)
  | or (p q : Cond)
  | not (p : Cond)
  | tt
  | ff
  deriving Repr, Inhabited

/-- 한 경우: 잣대 값과 입력 칸 값(없는 번호는 0과 거짓). -/
structure Env where
  vals : List Nat
  flags : List Bool
  deriving DecidableEq, Repr, Inhabited

def Env.v (e : Env) (m : Nat) : Nat := e.vals.getD m 0
def Env.f (e : Env) (i : Nat) : Bool := e.flags.getD i false

def Cond.eval (e : Env) : Cond → Bool
  | .atom a => a.c.holds a.t (e.v a.m)
  | .flag i => e.f i
  | .and p q => p.eval e && q.eval e
  | .or p q => p.eval e || q.eval e
  | .not p => !(p.eval e)
  | .tt => true
  | .ff => false

/-- 조건식 안의 문턱들. -/
def Cond.atoms : Cond → List Atom
  | .atom a => [a]
  | .flag _ => []
  | .and p q => p.atoms ++ q.atoms
  | .or p q => p.atoms ++ q.atoms
  | .not p => p.atoms
  | .tt => []
  | .ff => []

/-- 조건식 안의 입력 칸 번호들. -/
def Cond.flagIds : Cond → List Nat
  | .atom _ => []
  | .flag i => [i]
  | .and p q => p.flagIds ++ q.flagIds
  | .or p q => p.flagIds ++ q.flagIds
  | .not p => p.flagIds
  | .tt => []
  | .ff => []

/-! ## 대표값 -/

theorem foldl_max_ge_acc : ∀ (l : List Nat) (acc : Nat), acc ≤ l.foldl max acc
  | [], _ => Nat.le_refl _
  | a :: l, acc => by
    simp only [List.foldl_cons]
    exact Nat.le_trans (Nat.le_max_left acc a) (foldl_max_ge_acc l (max acc a))

theorem foldl_max_ge_mem : ∀ (l : List Nat) (acc a : Nat), a ∈ l → a ≤ l.foldl max acc
  | [], _, _, h => by simp at h
  | b :: l, acc, a, h => by
    simp only [List.foldl_cons]
    rcases List.mem_cons.1 h with h | h
    · subst h
      exact Nat.le_trans (Nat.le_max_right acc a) (foldl_max_ge_acc l (max acc a))
    · exact foldl_max_ge_mem l (max acc b) a h

theorem foldl_max_le : ∀ (l : List Nat) (acc x : Nat), acc ≤ x → (∀ a ∈ l, a ≤ x) → l.foldl max acc ≤ x
  | [], _, _, h, _ => h
  | b :: l, acc, x, h, hl => by
    simp only [List.foldl_cons]
    apply foldl_max_le l (max acc b) x
    · exact Nat.max_le.2 ⟨h, hl b (List.mem_cons_self ..)⟩
    · intro a ha
      exact hl a (List.mem_cons_of_mem _ ha)

theorem foldl_max_mem : ∀ (l : List Nat) (acc : Nat), l.foldl max acc = acc ∨ l.foldl max acc ∈ l
  | [], _ => Or.inl rfl
  | b :: l, acc => by
    simp only [List.foldl_cons]
    rcases foldl_max_mem l (max acc b) with h | h
    · rw [h]
      by_cases hb : acc ≤ b
      · right
        rw [Nat.max_eq_right hb]
        exact List.mem_cons_self ..
      · left
        exact Nat.max_eq_left (Nat.le_of_lt (Nat.lt_of_not_le hb))
    · right
      exact List.mem_cons_of_mem _ h

/-- 대표값: 문턱 목록 `crit` 가운데 `x` 이하인 것의 최댓값(없으면 0). -/
def repOf (crit : List Nat) (x : Nat) : Nat := (crit.filter (fun c => decide (c ≤ x))).foldl max 0

theorem repOf_le (crit : List Nat) (x : Nat) : repOf crit x ≤ x := by
  unfold repOf
  apply foldl_max_le _ 0 x (Nat.zero_le x)
  intro a ha
  simpa using (List.mem_filter.1 ha).2

theorem repOf_ge (crit : List Nat) (x c : Nat) (hc : c ∈ crit) (hx : c ≤ x) : c ≤ repOf crit x := by
  unfold repOf
  apply foldl_max_ge_mem
  exact List.mem_filter.2 ⟨hc, by simpa using hx⟩

theorem repOf_mem (crit : List Nat) (h0 : 0 ∈ crit) (x : Nat) : repOf crit x ∈ crit := by
  unfold repOf
  rcases foldl_max_mem (crit.filter (fun c => decide (c ≤ x))) 0 with h | h
  · rw [h]; exact h0
  · exact (List.mem_filter.1 h).1

/-- 문턱 하나의 참·거짓은 대표값에서도 같다(`t`와 `t+1`이 `crit`에 있으면). -/
theorem holds_rep (c : Cmp) (t x : Nat) (crit : List Nat) (ht : t ∈ crit) (ht1 : t + 1 ∈ crit) :
    c.holds t x = c.holds t (repOf crit x) := by
  have hle := repOf_le crit x
  have g0 := repOf_ge crit x t ht
  have g1 := repOf_ge crit x (t + 1) ht1
  cases c <;> simp only [Cmp.holds, decide_eq_decide]
  · constructor
    · intro h; exact g0 h
    · intro h; omega
  · constructor
    · intro h; have := g1 (by omega); omega
    · intro h; omega
  · constructor
    · intro h; omega
    · intro h
      by_cases h' : t + 1 ≤ x
      · have := g1 h'; omega
      · omega
  · constructor
    · intro h; omega
    · intro h
      by_cases h' : t ≤ x
      · have := g0 h'; omega
      · omega

/-- 잣대 `m`의 대표값 후보: 0, 그리고 그 잣대 문턱마다 `t`와 `t+1`. -/
def critOf (ats : List Atom) (m : Nat) : List Nat :=
  0 :: (ats.filter (fun a => a.m == m)).flatMap (fun a => [a.t, a.t + 1])

theorem critOf_zero (ats : List Atom) (m : Nat) : 0 ∈ critOf ats m := List.mem_cons_self ..

theorem critOf_t (ats : List Atom) (a : Atom) (h : a ∈ ats) : a.t ∈ critOf ats a.m := by
  unfold critOf
  apply List.mem_cons_of_mem
  rw [List.mem_flatMap]
  exact ⟨a, List.mem_filter.2 ⟨h, by simp⟩, by simp⟩

theorem critOf_t1 (ats : List Atom) (a : Atom) (h : a ∈ ats) : a.t + 1 ∈ critOf ats a.m := by
  unfold critOf
  apply List.mem_cons_of_mem
  rw [List.mem_flatMap]
  exact ⟨a, List.mem_filter.2 ⟨h, by simp⟩, by simp⟩

/-- 대표 경우: 잣대 `0 … nm-1`은 대표값으로, 입력 칸 `0 … nf-1`은 그대로. -/
def norm (ats : List Atom) (nm nf : Nat) (e : Env) : Env :=
  ⟨(List.range nm).map (fun m => repOf (critOf ats m) (e.v m)), (List.range nf).map (fun i => e.f i)⟩

theorem getD_map_range (n m : Nat) (g : Nat → Nat) (h : m < n) :
    ((List.range n).map g).getD m 0 = g m := by
  simp [List.getD_eq_getElem?_getD, h]

theorem getD_map_range_bool (n i : Nat) (g : Nat → Bool) (h : i < n) :
    ((List.range n).map g).getD i false = g i := by
  simp [List.getD_eq_getElem?_getD, h]

/-- 조건식이 쓰는 잣대·입력 칸이 범위 안이고 문턱이 `ats`에 들어 있으면, 대표 경우에서도 값이 같다. -/
theorem eval_norm (ats : List Atom) (nm nf : Nat) (e : Env) :
    ∀ (p : Cond), (∀ a ∈ p.atoms, a ∈ ats ∧ a.m < nm) → (∀ i ∈ p.flagIds, i < nf) →
      p.eval e = p.eval (norm ats nm nf e)
  | .atom a, ha, _ => by
    have ⟨hin, hm⟩ := ha a (by simp [Cond.atoms])
    simp only [Cond.eval, Env.v, norm]
    rw [getD_map_range nm a.m _ hm]
    exact holds_rep a.c a.t (e.vals.getD a.m 0) (critOf ats a.m) (critOf_t ats a hin) (critOf_t1 ats a hin)
  | .flag i, _, hf => by
    have hi := hf i (by simp [Cond.flagIds])
    simp only [Cond.eval, Env.f, norm]
    rw [getD_map_range_bool nf i _ hi]
  | .and p q, ha, hf => by
    simp only [Cond.atoms, List.mem_append] at ha
    simp only [Cond.flagIds, List.mem_append] at hf
    simp only [Cond.eval]
    rw [eval_norm ats nm nf e p (fun a h => ha a (Or.inl h)) (fun i h => hf i (Or.inl h)),
        eval_norm ats nm nf e q (fun a h => ha a (Or.inr h)) (fun i h => hf i (Or.inr h))]
  | .or p q, ha, hf => by
    simp only [Cond.atoms, List.mem_append] at ha
    simp only [Cond.flagIds, List.mem_append] at hf
    simp only [Cond.eval]
    rw [eval_norm ats nm nf e p (fun a h => ha a (Or.inl h)) (fun i h => hf i (Or.inl h)),
        eval_norm ats nm nf e q (fun a h => ha a (Or.inr h)) (fun i h => hf i (Or.inr h))]
  | .not p, ha, hf => by
    simp only [Cond.atoms] at ha
    simp only [Cond.flagIds] at hf
    simp only [Cond.eval]
    rw [eval_norm ats nm nf e p ha hf]
  | .tt, _, _ => rfl
  | .ff, _, _ => rfl

/-! ## 대표 경우 전부 -/

/-- 목록마다 하나씩 고른 모든 조합. -/
def product : List (List Nat) → List (List Nat)
  | [] => [[]]
  | l :: ls => l.flatMap (fun a => (product ls).map (fun xs => a :: xs))

/-- 각 위치에서 고른 값이 그 위치의 후보에 속하면 그 조합은 곱에 속한다. -/
private theorem map_mem_product (g : Nat → Nat) (h : Nat → List Nat) (l : List Nat)
    (hm : ∀ m ∈ l, g m ∈ h m) : l.map g ∈ product (l.map h) := by
  induction l with
  | nil => simp [product]
  | cons m l ih =>
    simp only [List.map_cons, product, List.mem_flatMap, List.mem_map]
    exact ⟨g m, hm m (List.mem_cons_self ..), l.map g,
      ih (fun k hk => hm k (List.mem_cons_of_mem _ hk)), rfl⟩
/-- 참·거짓 길이 `n` 목록 전부. -/
def allBools : Nat → List (List Bool)
  | 0 => [[]]
  | n + 1 => (allBools n).flatMap (fun bs => [bs ++ [false], bs ++ [true]])

theorem mem_allBools : ∀ (n : Nat) (g : Nat → Bool), (List.range n).map g ∈ allBools n
  | 0, _ => by simp [allBools]
  | n + 1, g => by
    simp only [allBools, List.mem_flatMap]
    refine ⟨(List.range n).map g, mem_allBools n g, ?_⟩
    rw [List.range_succ, List.map_append]
    cases g n <;> simp

/-- 대표 경우 전부. -/
def allEnvs (ats : List Atom) (nm nf : Nat) : List Env :=
  (product ((List.range nm).map (critOf ats))).flatMap
    (fun vs => (allBools nf).map (fun fs => ⟨vs, fs⟩))

theorem norm_mem (ats : List Atom) (nm nf : Nat) (e : Env) : norm ats nm nf e ∈ allEnvs ats nm nf := by
  unfold allEnvs norm
  rw [List.mem_flatMap]
  refine ⟨(List.range nm).map (fun m => repOf (critOf ats m) (e.v m)), ?_, ?_⟩
  · apply map_mem_product
    intro m _
    exact repOf_mem _ (critOf_zero ats m) _
  · rw [List.mem_map]
    exact ⟨_, mem_allBools nf (fun i => e.f i), rfl⟩

/-! ## 성질 검사 -/

/-- 조건 목록 `cs`가 범위 안이다(문턱이 `ats`에, 잣대 번호가 `nm` 미만, 입력 칸이 `nf` 미만). -/
def inScope (ats : List Atom) (nm nf : Nat) (cs : List Cond) : Bool :=
  cs.all (fun p => p.atoms.all (fun a => ats.contains a && decide (a.m < nm)) && p.flagIds.all (fun i => decide (i < nf)))

/-- 조건 목록의 문턱 전부. -/
def atomsOf (cs : List Cond) : List Atom := cs.flatMap Cond.atoms

/-- 잣대 수(조건 목록이 쓰는 가장 큰 번호 + 1). -/
def nmOf (cs : List Cond) : Nat := (atomsOf cs).foldl (fun acc a => max acc (a.m + 1)) 0

/-- 입력 칸 수(가장 큰 번호 + 1). -/
def nfOf (cs : List Cond) : Nat := (cs.flatMap Cond.flagIds).foldl (fun acc i => max acc (i + 1)) 0

/-- 조건 목록의 값(신호). -/
def sig (cs : List Cond) (e : Env) : List Bool := cs.map (fun p => p.eval e)

/-- 대표 경우 전부에서 `q (sig cs e)`가 참인지. -/
def checkAll (cs : List Cond) (q : List Bool → Bool) : Bool :=
  inScope (atomsOf cs) (nmOf cs) (nfOf cs) cs &&
    (allEnvs (atomsOf cs) (nmOf cs) (nfOf cs)).all (fun e => q (sig cs e))

theorem sig_norm (cs : List Cond) (ats : List Atom) (nm nf : Nat) (e : Env)
    (h : inScope ats nm nf cs = true) : sig cs e = sig cs (norm ats nm nf e) := by
  unfold sig
  apply List.map_congr_left
  intro p hp
  unfold inScope at h
  have hp' := List.all_eq_true.1 h p hp
  simp only [Bool.and_eq_true, List.all_eq_true, List.contains_iff_mem, decide_eq_true_eq] at hp'
  exact eval_norm ats nm nf e p (fun a ha => hp'.1 a ha) (fun i hi => hp'.2 i hi)

/-- 핵심 정리: 대표 경우 전부에서 참이면 모든 경우에서 참이다. -/
theorem checkAll_sound (cs : List Cond) (q : List Bool → Bool) (h : checkAll cs q = true) (e : Env) :
    q (sig cs e) = true := by
  unfold checkAll at h
  simp only [Bool.and_eq_true] at h
  obtain ⟨hs, hall⟩ := h
  rw [sig_norm cs _ _ _ e hs]
  exact List.all_eq_true.1 hall _ (norm_mem _ _ _ e)

/-- 대표 경우 가운데 `q`가 거짓인 첫 경우(반례 찾기). -/
def firstBad (cs : List Cond) (q : List Bool → Bool) : Option Env :=
  (allEnvs (atomsOf cs) (nmOf cs) (nfOf cs)).find? (fun e => !(q (sig cs e)))

/-- 참인 칸 수. -/
def countTrue (bs : List Bool) : Nat := (bs.filter id).length

/-- 정확히 하나(빠진 칸·겹침 둘 다 없음). -/
def exactlyOne (bs : List Bool) : Bool := countTrue bs == 1

/-- 하나 이상(빠진 칸 없음). -/
def atLeastOne (bs : List Bool) : Bool := decide (1 ≤ countTrue bs)

/-- 하나 이하(겹침 없음). -/
def atMostOne (bs : List Bool) : Bool := decide (countTrue bs ≤ 1)

end BldFire
