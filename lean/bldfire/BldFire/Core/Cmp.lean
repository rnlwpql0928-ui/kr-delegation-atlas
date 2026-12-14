/-!
# 비교 말

별표 문턱의 네 말(이상·초과·이하·미만)과 그 참·거짓. `Threshold`와 `Cond`가 같이 쓴다.
-/

namespace BldFire

/-- 문턱 비교. 원문 말과 하나씩 맞는다: 이상 = `ge`, 초과 = `gt`, 이하 = `le`, 미만 = `lt`. -/
inductive Cmp where
  | ge
  | gt
  | le
  | lt
  deriving DecidableEq, Repr, Inhabited

/-- 값 `x`가 문턱 `t`를 비교 `c`로 만족한다. -/
def Cmp.holds : Cmp → Nat → Nat → Bool
  | .ge, t, x => decide (t ≤ x)
  | .gt, t, x => decide (t < x)
  | .le, t, x => decide (x ≤ t)
  | .lt, t, x => decide (x < t)

end BldFire
