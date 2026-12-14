import BldFire.Core.Threshold

/-!
# 문턱 모듈 시험

- 맞는 나눔: 세 칸(30 미만 · 30 이상 500 미만 · 500 이상)이 모든 수를 정확히 한 번 담는다.
- 깨진 나눔(일부러 만든 것): 「300 이하」와 「300 이상」은 300에서 겹치고, 「300 미만」과 「300 초과」는 300에서 빈다.
  검사 함수가 이 둘을 거짓으로 내는지 본다(검사가 늘 참만 내지 않는다는 반증 시험).
- 30칸 나눔에서 `decide`가 견디는지 본다.
-/

namespace BldFire.ThresholdTest
open BldFire

def threeTier : List Ival :=
  [conjIval [(.lt, 30)], conjIval [(.ge, 30), (.lt, 500)], conjIval [(.ge, 500)]]

theorem threeTier_tiles : tiles threeTier = true := by decide +kernel

example : ∀ x, hits threeTier x = 1 := fun x => tiles_exactly_one threeTier threeTier_tiles x

/-- 겹침: 300 이하 / 300 이상. -/
def overlapAt300 : List Ival := [conjIval [(.le, 300)], conjIval [(.ge, 300)]]
theorem overlapAt300_not_tiles : tiles overlapAt300 = false := by decide +kernel
theorem overlapAt300_witness : hits overlapAt300 300 = 2 := by decide +kernel

/-- 빈틈: 300 미만 / 300 초과. -/
def gapAt300 : List Ival := [conjIval [(.lt, 300)], conjIval [(.gt, 300)]]
theorem gapAt300_not_tiles : tiles gapAt300 = false := by decide +kernel
theorem gapAt300_witness : hits gapAt300 300 = 0 := by decide +kernel

/-- 30칸 나눔(크기 시험). -/
def thirty : List Ival :=
  (List.range 29).map (fun k => conjIval [(.ge, 100 * k), (.lt, 100 * (k + 1))]) ++ [conjIval [(.ge, 2900)]]
theorem thirty_tiles : tiles thirty = true := by decide +kernel

/-- 모든 자연수에서 이상과 미만은 서로 여집합이다. -/
theorem ge_lt_complement (t x : Nat) : Cmp.holds .ge t x = !(Cmp.holds .lt t x) := by
  change decide (t ≤ x) = !(decide (x < t))
  rw [Bool.eq_iff_iff, decide_eq_true_iff, Bool.not_eq_true', decide_eq_false_iff_not, Nat.not_lt]

end BldFire.ThresholdTest
