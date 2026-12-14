import BldFire.Core.Cmp

/-!
# 문턱: 이상·초과·이하·미만

별표의 결정표는 「바닥면적의 합계가 1천㎡ 미만」처럼 수 하나와 비교 하나로 된 문턱을 겹쳐 쓴다.
이 모듈은 문턱 하나를 반열린 구간 `[lo, hi)`로 바꾸고, 구간 목록이 자연수 전체를 빈틈·겹침 없이
나누는지(`tiles`)를 계산하는 함수와, 그 계산이 맞다는 정리를 둔다.

- 수는 원문 단위 그대로 자연수다(㎡·m·명·층·배). 원문에 소수가 나오면 그 표의 모듈에서 단위를 바꾸고
  `sources.json`의 `numbers_not_from_text`에 적는다.
- `tiles_exactly_one`: `tiles l = true`이면 모든 `x`에 대해 `l` 가운데 `x`를 담는 구간이 정확히 하나다.
  그래서 표 하나의 칸을 구간 목록으로 옮긴 뒤 `tiles … = true`를 `decide`로 보이면 「빠진 칸 없음」과
  「겹침 없음」이 모든 수에 대해 증명된다(격자 몇 점이 아니라 전부).
- `tiles`가 거짓이면 빈틈이나 겹침이 있다. 그 자리는 반례 수 하나를 `decide`로 보여 「불일치 후보」로 낸다.
-/

namespace BldFire

/-- 반열린 구간 `[lo, hi)`. `hi = none`이면 위가 열려 있다. -/
structure Ival where
  lo : Nat
  hi : Option Nat
  deriving DecidableEq, Repr, Inhabited

/-- 위 끝 아래인가(`none`이면 늘 참). -/
def Ival.below : Option Nat → Nat → Bool
  | none, _ => true
  | some h, x => decide (x < h)

theorem Ival.below_none (x : Nat) : Ival.below none x = true := rfl
theorem Ival.below_some (h x : Nat) : Ival.below (some h) x = decide (x < h) := rfl

/-- `x`가 구간 안에 있다. -/
def Ival.mem (i : Ival) (x : Nat) : Bool := decide (i.lo ≤ x) && Ival.below i.hi x

/-- 문턱 하나를 구간으로. -/
def Cmp.toIval : Cmp → Nat → Ival
  | .ge, t => ⟨t, none⟩
  | .gt, t => ⟨t + 1, none⟩
  | .le, t => ⟨0, some (t + 1)⟩
  | .lt, t => ⟨0, some t⟩

theorem Cmp.toIval_mem (c : Cmp) (t x : Nat) : (c.toIval t).mem x = c.holds t x := by
  rw [Bool.eq_iff_iff]
  cases c <;> simp [Cmp.toIval, Ival.mem, Ival.below, Cmp.holds,
    Nat.succ_le_iff, Nat.lt_succ_iff]
  exact decide_eq_true_iff

/-- 위 끝 둘 가운데 작은 것(`none`은 끝없음). -/
def minHi : Option Nat → Option Nat → Option Nat
  | none, b => b
  | some a, none => some a
  | some a, some b => some (min a b)

/-- 두 구간의 겹친 부분. -/
def Ival.inter (i j : Ival) : Ival := ⟨max i.lo j.lo, minHi i.hi j.hi⟩

theorem Ival.inter_mem (i j : Ival) (x : Nat) : (i.inter j).mem x = (i.mem x && j.mem x) := by
  obtain ⟨a, ha⟩ := i
  obtain ⟨b, hb⟩ := j
  rw [Bool.eq_iff_iff]
  cases ha <;> cases hb <;>
    simp only [Ival.inter, Ival.mem, minHi, Ival.below_none, Ival.below_some, Bool.and_eq_true,
      decide_eq_true_eq, and_true, Nat.max_le, Nat.lt_min] <;>
    exact ⟨fun h => by omega, fun h => by omega⟩

/-- 문턱 여럿을 모두 만족하는 구간(「A 이상 B 미만」). 빈 목록은 자연수 전체. -/
def conjIval : List (Cmp × Nat) → Ival
  | [] => ⟨0, none⟩
  | (c, t) :: rest => (c.toIval t).inter (conjIval rest)

theorem conjIval_mem (l : List (Cmp × Nat)) (x : Nat) :
    (conjIval l).mem x = l.all (fun p => p.1.holds p.2 x) := by
  induction l with
  | nil => simp [conjIval, Ival.mem, Ival.below]
  | cons p rest ih =>
    obtain ⟨c, t⟩ := p
    simp only [conjIval, Ival.inter_mem, Cmp.toIval_mem, ih, List.all_cons]

/-- `s`부터 시작해 구간들이 빈틈 없이 이어지고, 마지막 구간은 위가 열려 있다. 구간마다 비어 있지 않다. -/
def chainFrom : Nat → List Ival → Bool
  | _, [] => false
  | s, [i] => i.lo == s && i.hi == none
  | s, i :: j :: rest =>
    i.lo == s && i.hi == some j.lo && decide (i.lo < j.lo) && chainFrom j.lo (j :: rest)

/-- 구간 목록이 자연수 전체를 빈틈·겹침 없이 나눈다(0부터 차례대로). -/
def tiles (l : List Ival) : Bool := chainFrom 0 l

theorem chainFrom_lo : ∀ (s : Nat) (l : List Ival), chainFrom s l = true → ∀ i ∈ l, s ≤ i.lo
  | _, [], h, _, _ => by simp [chainFrom] at h
  | s, [i], h, k, hk => by
    simp only [chainFrom, Bool.and_eq_true, beq_iff_eq] at h
    simp only [List.mem_singleton] at hk
    subst hk
    omega
  | s, i :: j :: rest, h, k, hk => by
    simp only [chainFrom, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq] at h
    obtain ⟨⟨⟨h1, _⟩, h3⟩, h4⟩ := h
    have ih := chainFrom_lo j.lo (j :: rest) h4
    rcases List.mem_cons.1 hk with hk | hk
    · subst hk
      omega
    · have := ih k hk
      omega

theorem filter_nil_below (l : List Ival) (x : Nat) (h : ∀ i ∈ l, x < i.lo) :
    l.filter (fun i => i.mem x) = [] := by
  rw [List.filter_eq_nil_iff]
  intro i hi
  have := h i hi
  have hn : ¬ i.lo ≤ x := by omega
  simp [Ival.mem, hn]

theorem chainFrom_one : ∀ (s : Nat) (l : List Ival), chainFrom s l = true →
    ∀ x, s ≤ x → (l.filter (fun i => i.mem x)).length = 1
  | _, [], h, _, _ => by simp [chainFrom] at h
  | s, [i], h, x, hx => by
    simp only [chainFrom, Bool.and_eq_true, beq_iff_eq] at h
    obtain ⟨h1, h2⟩ := h
    have hm : i.mem x = true := by
      simp only [Ival.mem, h2, Ival.below_none, Bool.and_true, decide_eq_true_eq]
      omega
    simp [hm]
  | s, i :: j :: rest, h, x, hx => by
    simp only [chainFrom, Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq] at h
    obtain ⟨⟨⟨h1, h2⟩, h3⟩, h4⟩ := h
    by_cases hlt : x < j.lo
    · have hm : i.mem x = true := by
        simp only [Ival.mem, h2, Ival.below_some, Bool.and_eq_true, decide_eq_true_eq]
        omega
      have hrest : (j :: rest).filter (fun i => i.mem x) = [] := by
        apply filter_nil_below
        intro k hk
        have := chainFrom_lo j.lo (j :: rest) h4 k hk
        omega
      rw [List.filter_cons]
      simp only [hm, ↓reduceIte]
      rw [hrest]
      rfl
    · have hm : i.mem x = false := by
        have hn : ¬ x < j.lo := hlt
        simp [Ival.mem, Ival.below, h2, hn]
      have ih := chainFrom_one j.lo (j :: rest) h4 x (by omega)
      rw [List.filter_cons]
      simp only [hm, Bool.false_eq_true, ↓reduceIte]
      exact ih

/-- 핵심 정리: 나눔이 맞으면 모든 수가 정확히 한 칸에 든다. -/
theorem tiles_exactly_one (l : List Ival) (h : tiles l = true) (x : Nat) :
    (l.filter (fun i => i.mem x)).length = 1 :=
  chainFrom_one 0 l h x (Nat.zero_le x)

/-- 값 `x`를 담는 칸의 수(나눔이 깨진 표에서 반례를 보일 때 쓴다: 0이면 빈틈, 2 이상이면 겹침). -/
def hits (l : List Ival) (x : Nat) : Nat := (l.filter (fun i => i.mem x)).length

end BldFire
