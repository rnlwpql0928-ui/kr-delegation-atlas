/-!
# N3 환경·식품 핵심 3법 + 중대재해처벌법 공용 구간·문턱 커널 (`EnvFood.Core.Threshold`)

원문 비교말(`이상` `ge` · `초과` `gt` · `이하` `le` · `미만` `lt`)을 반열린 구간 `[lo, hi)`로
옮기고, 그 변환이 원문 조건과 모든 자연수에서 동치임(`Cond.toIval_mem`)과 빈틈·겹침 없는 분할이
정확히 한 칸 적중을 보장함(`Cond.tiles_exactly_one`, `Cond.tilesFrom_exactly_one`)을 증명한다.
-/

namespace EnvFood

inductive Cmp where
  | ge
  | gt
  | le
  | lt
  deriving DecidableEq, Repr

def Cmp.holds : Cmp → Nat → Nat → Bool
  | .ge, t, x => decide (t ≤ x)
  | .gt, t, x => decide (t < x)
  | .le, t, x => decide (x ≤ t)
  | .lt, t, x => decide (x < t)

abbrev Cond := List (Cmp × Nat)

def Cond.holds (c : Cond) (x : Nat) : Bool :=
  c.all (fun p => p.1.holds p.2 x)

structure Ival where
  lo : Nat
  hi : Option Nat
  deriving DecidableEq, Repr

def Ival.below (i : Ival) (x : Nat) : Bool :=
  match i.hi with
  | none => true
  | some h => decide (x < h)

def Ival.mem (i : Ival) (x : Nat) : Bool :=
  decide (i.lo ≤ x) && i.below x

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

def minHi : Option Nat → Option Nat → Option Nat
  | none, b => b
  | some a, none => some a
  | some a, some b => some (min a b)

def Ival.inter (i j : Ival) : Ival :=
  ⟨max i.lo j.lo, minHi i.hi j.hi⟩

theorem max_le_iff_ef (a b x : Nat) : max a b ≤ x ↔ a ≤ x ∧ b ≤ x :=
  ⟨fun h => ⟨by omega, by omega⟩, fun h => by obtain ⟨h1, h2⟩ := h; omega⟩

theorem lt_min_iff_ef (a b x : Nat) : x < min a b ↔ x < a ∧ x < b :=
  ⟨fun h => ⟨by omega, by omega⟩, fun h => by obtain ⟨h1, h2⟩ := h; omega⟩

theorem Ival.below_inter (i j : Ival) (x : Nat) :
    (i.inter j).below x = (i.below x && j.below x) := by
  obtain ⟨a, ha⟩ := i
  obtain ⟨b, hb⟩ := j
  cases ha <;> cases hb <;> simp only [Ival.inter, Ival.below, minHi, Bool.true_and, Bool.and_true]
  rename_i p q
  rw [Bool.eq_iff_iff]
  simp only [Bool.and_eq_true, decide_eq_true_eq]
  exact lt_min_iff_ef p q x

theorem Ival.inter_mem (i j : Ival) (x : Nat) :
    (i.inter j).mem x = (i.mem x && j.mem x) := by
  have hb := Ival.below_inter i j x
  have hl : decide ((i.inter j).lo ≤ x) = (decide (i.lo ≤ x) && decide (j.lo ≤ x)) := by
    rw [Bool.eq_iff_iff, Bool.and_eq_true, decide_eq_true_eq, decide_eq_true_eq, decide_eq_true_eq]
    exact max_le_iff_ef i.lo j.lo x
  unfold Ival.mem
  rw [hl, hb]
  generalize decide (i.lo ≤ x) = A
  generalize decide (j.lo ≤ x) = B
  generalize i.below x = C
  generalize j.below x = D
  cases A <;> cases B <;> cases C <;> cases D <;> rfl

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

def chainFrom : Nat → List Ival → Bool
  | _, [] => false
  | s, [i] => i.lo == s && i.hi == none
  | s, i :: j :: rest =>
      i.lo == s && i.hi == some j.lo && decide (s < j.lo) && chainFrom j.lo (j :: rest)

def tiles (l : List Ival) : Bool :=
  chainFrom 0 l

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
        exact ⟨by omega, hlt⟩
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

theorem tiles_exactly_one (l : List Ival) (h : tiles l = true) (x : Nat) :
    (l.filter (fun i => i.mem x)).length = 1 :=
  chainFrom_one 0 l h x (Nat.zero_le x)

def Cond.tiles (rows : List Cond) : Bool :=
  _root_.EnvFood.tiles (rows.map Cond.toIval)

theorem Cond.tiles_exactly_one (rows : List Cond) (h : Cond.tiles rows = true) (x : Nat) :
    (rows.filter (fun c => Cond.holds c x)).length = 1 := by
  have e := _root_.EnvFood.tiles_exactly_one (rows.map Cond.toIval) h x
  rw [List.filter_map, List.length_map] at e
  have hf : ((fun i : Ival => i.mem x) ∘ Cond.toIval) = (fun c => Cond.holds c x) := by
    funext c
    simp only [Function.comp_apply, Cond.toIval_mem]
  rw [hf] at e
  exact e

def Cond.tilesFrom (s : Nat) (rows : List Cond) : Bool :=
  chainFrom s (rows.map Cond.toIval)

theorem Cond.tilesFrom_exactly_one (s : Nat) (rows : List Cond) (h : Cond.tilesFrom s rows = true)
    (x : Nat) (hx : s ≤ x) : (rows.filter (fun c => Cond.holds c x)).length = 1 := by
  have e := _root_.EnvFood.chainFrom_one s (rows.map Cond.toIval) h x hx
  rw [List.filter_map, List.length_map] at e
  have hf : ((fun i : Ival => i.mem x) ∘ Cond.toIval) = (fun c => Cond.holds c x) := by
    funext c
    simp only [Function.comp_apply, Cond.toIval_mem]
  rw [hf] at e
  exact e

def Cond.hits (rows : List Cond) (x : Nat) : Nat :=
  (rows.filter (fun c => Cond.holds c x)).length

def strictlyDecreasing : List Nat → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest => decide (b < a) && strictlyDecreasing (b :: rest)

def nonIncreasing : List Nat → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest => decide (b ≤ a) && nonIncreasing (b :: rest)

def strictlyIncreasing : List Nat → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest => decide (a < b) && strictlyIncreasing (b :: rest)

def nonDecreasing : List Nat → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest => decide (a ≤ b) && nonDecreasing (b :: rest)

end EnvFood
