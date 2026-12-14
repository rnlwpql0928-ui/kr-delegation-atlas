/-!
# 위임 범위 — 상위 법령이 자치법규에 넘긴 숫자 테두리

상위 조문이 「…의 범위에서 조례로 정한다」처럼 숫자 테두리를 주고 자치법규가 그 안에서 값을 정한 자리를 다룬다.

- 값과 테두리는 음이 아닌 분수 `Frac`(분자·분모 자연수)로 적는다. 「100분의 50」= `⟨50, 100⟩`, 「4배」= `⟨4, 1⟩`,
  「2분의 1」= `⟨1, 2⟩`, 금액·길이처럼 단위가 있는 수는 그 단위의 자연수(`⟨30000000, 1⟩`)다. 단위는 사슬 기록
  (`spec/chains.csv`의 `range_unit`)이 맞춰 주고, 이 모듈은 같은 단위끼리만 견준다는 것을 전제로 한다.
- 비교는 곱셈으로 한다(`a/b ≤ c/d` ⇔ `a·d ≤ c·b`, 분모가 0이 아닐 때). 분모가 0인 값은 `wf`가 거짓이라 어떤 판정에서도
  「범위 안」이 되지 않는다.
- 정리가 보장하는 것: 생성 모듈의 `inRange`가 참이면 그 값은 적힌 테두리 안이다(`Bound.holds_le` 등). 값을 원문에서 옳게
  읽었는지는 증명하지 않는다 — 그것은 두 길(결정적 추출기·모델 읽기) 대조와 원문 인용으로 사람이 본다.
-/

namespace LawPro

/-- 음이 아닌 분수 `num / den`. -/
structure Frac where
  num : Nat
  den : Nat
  deriving DecidableEq, Repr, Inhabited

namespace Frac

/-- 분모가 0이 아니다. -/
def wf (a : Frac) : Bool := a.den != 0

/-- `a ≤ b` (분모가 0이 아닐 때 뜻이 있다). -/
def le (a b : Frac) : Bool := Nat.ble (a.num * b.den) (b.num * a.den)

/-- `a < b`. -/
def lt (a b : Frac) : Bool := Nat.blt (a.num * b.den) (b.num * a.den)

/-- `base × (1 - r)` — `r ≤ 1`일 때의 아래 끝. -/
def scaleDown (base r : Frac) : Frac := ⟨base.num * (r.den - r.num), base.den * r.den⟩

/-- `base × (1 + r)` — 위 끝. -/
def scaleUp (base r : Frac) : Frac := ⟨base.num * (r.den + r.num), base.den * r.den⟩

theorem le_iff (a b : Frac) : a.le b = true ↔ a.num * b.den ≤ b.num * a.den := by
  simp [le, Nat.ble_eq]

theorem lt_iff (a b : Frac) : a.lt b = true ↔ a.num * b.den < b.num * a.den := by
  simp [lt, Nat.blt_eq]

end Frac

/-- 상위 조문이 준 테두리. 글의 낱말과 짝: 이하·이내·「…의 범위에서」(`le`), 미만(`lt`), 이상(`ge`), 초과(`gt`),
「○ 이상 ○ 이하」(`between`), 「기준값의 r 범위에서 가감」(`pm`). -/
inductive Bound where
  | le (hi : Frac)
  | lt (hi : Frac)
  | ge (lo : Frac)
  | gt (lo : Frac)
  | between (lo hi : Frac)
  | pm (base rate : Frac)
  deriving Repr, Inhabited

namespace Bound

/-- 테두리 자체가 뜻이 있다(분모가 0이 아니고, `between`은 아래 ≤ 위, `pm`의 비율은 1 이하). -/
def wf : Bound → Bool
  | .le hi | .lt hi => hi.wf
  | .ge lo | .gt lo => lo.wf
  | .between lo hi => lo.wf && hi.wf && lo.le hi
  | .pm base rate => base.wf && rate.wf && rate.le ⟨1, 1⟩

/-- 값 `v`가 테두리 안이다. -/
def holds : Bound → Frac → Bool
  | .le hi, v => v.wf && v.le hi
  | .lt hi, v => v.wf && v.lt hi
  | .ge lo, v => v.wf && lo.le v
  | .gt lo, v => v.wf && lo.lt v
  | .between lo hi, v => v.wf && lo.le v && v.le hi
  | .pm base rate, v => v.wf && (Frac.scaleDown base rate).le v && v.le (Frac.scaleUp base rate)

theorem holds_le {hi v : Frac} (h : (Bound.le hi).holds v = true) :
    v.den ≠ 0 ∧ v.num * hi.den ≤ hi.num * v.den := by
  simp only [holds, Bool.and_eq_true] at h
  refine ⟨?_, (Frac.le_iff v hi).1 h.2⟩
  have h1 := h.1
  simp [Frac.wf] at h1
  exact h1

theorem holds_between {lo hi v : Frac} (h : (Bound.between lo hi).holds v = true) :
    lo.num * v.den ≤ v.num * lo.den ∧ v.num * hi.den ≤ hi.num * v.den := by
  simp only [holds, Bool.and_eq_true] at h
  exact ⟨(Frac.le_iff lo v).1 h.1.2, (Frac.le_iff v hi).1 h.2⟩

end Bound

/-- 위임 사슬 하나: 상위 노드 id, 사슬 id(`spec/chains.csv`의 `chain_id`), 테두리, 원문 근거 조각. -/
structure Chain where
  id : String
  upper : String
  bound : Bound
  quote : String
  deriving Repr, Inhabited

/-- 자치법규가 정한 값 하나: 자치법규 노드 id, 값, 원문 조각, 읽은 방법(`machine`·`model`·`both`). -/
structure LocalValue where
  site : String
  value : Frac
  quote : String
  readBy : String
  deriving Repr, Inhabited

/-- 값이 사슬의 테두리 안이다. -/
def LocalValue.inRange (c : Chain) (v : LocalValue) : Bool := c.bound.wf && c.bound.holds v.value

/-- 범위 밖 후보: 테두리는 뜻이 있고 값은 그 안에 들지 않는다. -/
def LocalValue.outOfRange (c : Chain) (v : LocalValue) : Bool := c.bound.wf && !c.bound.holds v.value && v.value.wf

/-! ## 예시 — 판정 함수마다 만족·불만족 예시 하나 이상 -/

-- 「그 주차요금의 4배 이내」: 2배는 안, 5배는 밖
example : (Bound.le ⟨4, 1⟩).holds ⟨2, 1⟩ = true := by decide
example : (Bound.le ⟨4, 1⟩).holds ⟨5, 1⟩ = false := by decide
-- 「2분의 1의 범위에서」: 100분의 50은 안(경계), 100분의 60은 밖
example : (Bound.le ⟨1, 2⟩).holds ⟨50, 100⟩ = true := by decide
example : (Bound.le ⟨1, 2⟩).holds ⟨60, 100⟩ = false := by decide
-- 「표준세율 1000분의 2의 100분의 50 범위에서 가감」: 1000분의 1 ~ 1000분의 3
example : (Bound.pm ⟨2, 1000⟩ ⟨50, 100⟩).holds ⟨1, 1000⟩ = true := by decide
example : (Bound.pm ⟨2, 1000⟩ ⟨50, 100⟩).holds ⟨3, 1000⟩ = true := by decide
example : (Bound.pm ⟨2, 1000⟩ ⟨50, 100⟩).holds ⟨35, 10000⟩ = false := by decide
-- 미만·이상·초과·사이
example : (Bound.lt ⟨10, 1⟩).holds ⟨10, 1⟩ = false := by decide
example : (Bound.lt ⟨10, 1⟩).holds ⟨9, 1⟩ = true := by decide
example : (Bound.ge ⟨3, 1⟩).holds ⟨3, 1⟩ = true := by decide
example : (Bound.ge ⟨3, 1⟩).holds ⟨2, 1⟩ = false := by decide
example : (Bound.gt ⟨3, 1⟩).holds ⟨3, 1⟩ = false := by decide
example : (Bound.between ⟨1, 1⟩ ⟨5, 1⟩).holds ⟨5, 1⟩ = true := by decide
example : (Bound.between ⟨1, 1⟩ ⟨5, 1⟩).holds ⟨6, 1⟩ = false := by decide
-- 분모 0인 값은 어떤 테두리에도 들지 않는다
example : (Bound.le ⟨4, 1⟩).holds ⟨1, 0⟩ = false := by decide
-- 뜻이 없는 테두리(아래 > 위)는 wf가 거짓
example : (Bound.between ⟨5, 1⟩ ⟨1, 1⟩).wf = false := by decide
example : (Bound.pm ⟨2, 1000⟩ ⟨50, 100⟩).wf = true := by decide

end LawPro
