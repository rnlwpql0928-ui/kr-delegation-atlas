import Osh.Core.Threshold

/-!
# 산업안전보건법 제167조~제175조 및 시행령 별표 35 — 벌칙·과태료 상한 및 감경·하한 구조

- `@source` `KR:act:001766:20261208#167-1`, `#167-2`, `#168-0`, `#169-0`, `#170-0`, `#171-0`,
  `#172-0`, `#175-1`, `#175-2`, `#175-3`, `#175-4`, `#175-5`, `#175-6`,
  `KR:decree:003786:20261208#119-0`, `#byeolpyo-35`
- 원문 파일: `upstream/central_web/285379_20261208.html`,
  `upstream/attached/292361_20261208/35.json` (`<개정 2026. 12. 7.>`, 제1·2·3호 전문)
- 법정 전제조건(AD-07 및 COS 교차 검수 PEN-01~PEN-06 반영):
  - `PEN-01`: `영 별표 35 제1호 다목` 재량 감경은 적극적 감경 사유 인정(`hasDiscretionaryReason = true`) AND 미체납(`hasArrears = false`)을 모두 요구.
  - `PEN-02`: `영 별표 35 제3호` 규모별 감경 비율은 닫힌 열거형 `ScaleBand`(70%·80%·90%·100%)로 제한하여 원문에 없는 임의 비율 입력을 타입 수준에서 차단.
  - `PEN-03`: `법 제167조제2항` 재범 가중은 제167조제1항 형 확정(`priorArt167FinalConviction = true`) ∧ 확정 후 5년 이내 재범(`within5Years = true`)을 모두 요구.
  - `PEN-06`: 과태료 감경 산식은 **원(won)** 단위(`100만원 = 1,000,000원`)로 계산하여 1만원 단위 나눗셈 절삭 오차를 제거.
-/

namespace Osh.Penalty.Structure

open Osh

/-- 법 제167조~제172조 형사 벌칙 상한(징역: 월, 벌금: 만원). -/
structure CriminalTier where
  article : Nat
  maxPrisonMonths : Nat
  maxFineManwon : Nat
  deriving DecidableEq, Repr

/-- 법 제167조제1항(7년/1억), 제168조(5년/5천만), 제169조(3년/3천만),
    제170조(1년/1천만), 제171조(벌금 1천만), 제172조(벌금 500만). -/
def criminalTiers : List CriminalTier :=
  [ ⟨167, 84, 10000⟩
  , ⟨168, 60, 5000⟩
  , ⟨169, 36, 3000⟩
  , ⟨170, 12, 1000⟩
  , ⟨171, 0, 1000⟩
  , ⟨172, 0, 500⟩
  ]

/-- 법 제167조제2항: 제1항 죄 형 확정 후 5년 이내 재범 가중 상한(PEN-03). -/
def art167MaxPrisonMonths (priorArt167FinalConviction : Bool) (within5Years : Bool) : Nat :=
  if priorArt167FinalConviction && within5Years then 84 + 84 / 2 else 84

def art167MaxFineManwon (priorArt167FinalConviction : Bool) (within5Years : Bool) : Nat :=
  if priorArt167FinalConviction && within5Years then 10000 + 10000 / 2 else 10000

/-- 법 제175조제1항~제6항 과태료 법정 상한(만원): 5000, 3000, 1500, 1000, 500, 300. -/
def adminFineCeilingsManwon : List Nat :=
  [5000, 3000, 1500, 1000, 500, 300]

/-- 영 별표 35 제3호: 법정 규모별 감경 구간(PEN-02: 닫힌 타입으로 70·80·90·100% 외 입력 차단). -/
inductive ScaleBand where
  /-- 다목: 상시근로자 10명(공사금액 3억원) 미만 → 100분의 70 -/
  | rate70
  /-- 나목: 상시근로자 10명(3억원) 이상 50명(10억원) 미만 → 100분의 80 -/
  | rate80
  /-- 가목: 상시근로자 50명(10억원) 이상 100명(40억원) 미만 → 100분의 90 -/
  | rate90
  /-- 제3호 비해당(100명 이상 / 40억원 이상) → 100분의 100 -/
  | rate100
  deriving DecidableEq, Repr

def ScaleBand.pct : ScaleBand → Nat
  | .rate70 => 70
  | .rate80 => 80
  | .rate90 => 90
  | .rate100 => 100

def scaleBandByWorkers (workers : Nat) : ScaleBand :=
  if workers < 10 then .rate70
  else if workers < 50 then .rate80
  else if workers < 100 then .rate90
  else .rate100

def scaleBandByConstEok (amountEok : Nat) : ScaleBand :=
  if amountEok < 3 then .rate70
  else if amountEok < 10 then .rate80
  else if amountEok < 40 then .rate90
  else .rate100

def scaleRateByWorkers (workers : Nat) : Nat :=
  (scaleBandByWorkers workers).pct

def scaleRateByConstEok (amountEok : Nat) : Nat :=
  (scaleBandByConstEok amountEok).pct

def scaleWorkerConds : List Cond :=
  [ [(.lt, 10)]
  , [(.ge, 10), (.lt, 50)]
  , [(.ge, 50), (.lt, 100)]
  , [(.ge, 100)]
  ]

def scaleConstConds : List Cond :=
  [ [(.lt, 3)]
  , [(.ge, 3), (.lt, 10)]
  , [(.ge, 10), (.lt, 40)]
  , [(.ge, 40)]
  ]

/-- 영 별표 35 제1호 가·나목 및 제2호: 최근 5년 내 동일 행위 부과처분 차수 목록 중 최고 차수의 다음 차수
    (PEN-P2-01: 처분 횟수가 아니라 최고 차수 + 1; 중대재해·중대산업사고 조사·감독 적발 시 3차 강제). -/
def highestPriorTier (priorTiersWithin5Y : List Nat) : Nat :=
  priorTiersWithin5Y.foldl max 0

def effectiveViolationTier (priorTiersWithin5Y : List Nat)
    (isSeriousAccidentInspection : Bool) : Nat :=
  if isSeriousAccidentInspection then 3
  else min 3 (highestPriorTier priorTiersWithin5Y + 1)

/-- 영 별표 35 제1호 다·라·마목 및 제3호 통합 과태료 산출(단위: 원, 100만원 = 1,000,000원).
    - `baseWon`: 제4호 개별기준 과태료(원)
    - `band`: 제3호 법정 규모 구간(70/80/90/100%, PEN-02)
    - `hasDiscretionaryReason`: 제1호 다목 1)·2) 적극적 감경 사유 인정 여부(PEN-01)
    - `discCutPct`: 제1호 다목 재량 감경률(0..50; 사유 미인정 또는 체납 시 0 강제)
    - `hasArrears`: 제1호 다목 단서 과태료 체납 여부
    - 제1호 마목: `baseWon < 1,000,000`이면 감경 불가; 감경 후 `1,000,000원` 미만이면 `1,000,000원`.
    - 제1호 라목: 총 감경액은 `baseWon / 2` 초과 불가. -/
def applyFineReductionWon (baseWon : Nat) (band : ScaleBand)
    (hasDiscretionaryReason : Bool) (discCutPct : Nat) (hasArrears : Bool) : Nat :=
  if baseWon < 1000000 then
    baseWon
  else
    let scaleCut := baseWon - (baseWon * band.pct) / 100
    let effectiveDisc := if hasDiscretionaryReason && !hasArrears then min discCutPct 50 else 0
    let discCut := (baseWon * effectiveDisc) / 100
    let totalCut := min (scaleCut + discCut) (baseWon / 2)
    max 1000000 (baseWon - totalCut)

theorem criminal_prison_nonIncreasing :
    nonIncreasing (criminalTiers.map CriminalTier.maxPrisonMonths) = true := by
  decide

theorem criminal_fine_nonIncreasing :
    nonIncreasing (criminalTiers.map CriminalTier.maxFineManwon) = true := by
  decide

theorem art167_recidivism_aggravation :
    art167MaxPrisonMonths false true = 84 ∧
    art167MaxPrisonMonths true false = 84 ∧
    art167MaxPrisonMonths true true = 126 ∧
    art167MaxFineManwon false true = 10000 ∧
    art167MaxFineManwon true false = 10000 ∧
    art167MaxFineManwon true true = 15000 := by
  decide

theorem admin_fine_ceilings_strictly_decreasing :
    strictlyDecreasing adminFineCeilingsManwon = true := by
  decide

theorem scale_band_pct_bounds (b : ScaleBand) :
    70 ≤ b.pct ∧ b.pct ≤ 100 := by
  cases b <;> decide

theorem scale_worker_tiles : Cond.tiles scaleWorkerConds = true := by
  decide

theorem scale_worker_exactly_one (w : Nat) :
    (scaleWorkerConds.filter (fun c => Cond.holds c w)).length = 1 :=
  Cond.tiles_exactly_one scaleWorkerConds scale_worker_tiles w

theorem scale_const_tiles : Cond.tiles scaleConstConds = true := by
  decide

theorem scale_const_exactly_one (a : Nat) :
    (scaleConstConds.filter (fun c => Cond.holds c a)).length = 1 :=
  Cond.tiles_exactly_one scaleConstConds scale_const_tiles a

theorem scaleRateByWorkers_monotone {w1 w2 : Nat} (hle : w1 ≤ w2) :
    scaleRateByWorkers w1 ≤ scaleRateByWorkers w2 := by
  unfold scaleRateByWorkers scaleBandByWorkers
  by_cases h1 : w1 < 10
  · simp only [h1, ↓reduceIte, ScaleBand.pct]
    have hb := scale_band_pct_bounds (scaleBandByWorkers w2)
    unfold scaleBandByWorkers at hb
    exact hb.1
  · by_cases h2 : w1 < 50
    · have k1 : ¬(w2 < 10) := by omega
      by_cases k2 : w2 < 50
      · simp [h1, h2, k1, k2, ScaleBand.pct]
      · by_cases k3 : w2 < 100 <;> simp [h1, h2, k1, k2, k3, ScaleBand.pct]
    · by_cases h3 : w1 < 100
      · have k1 : ¬(w2 < 10) := by omega
        have k2 : ¬(w2 < 50) := by omega
        by_cases k3 : w2 < 100 <;> simp [h1, h2, h3, k1, k2, k3, ScaleBand.pct]
      · have k1 : ¬(w2 < 10) := by omega
        have k2 : ¬(w2 < 50) := by omega
        have k3 : ¬(w2 < 100) := by omega
        simp [h1, h2, h3, k1, k2, k3, ScaleBand.pct]

theorem scaleRateByConst_monotone {a1 a2 : Nat} (hle : a1 ≤ a2) :
    scaleRateByConstEok a1 ≤ scaleRateByConstEok a2 := by
  unfold scaleRateByConstEok scaleBandByConstEok
  by_cases h1 : a1 < 3
  · simp only [h1, ↓reduceIte, ScaleBand.pct]
    have hb := scale_band_pct_bounds (scaleBandByConstEok a2)
    unfold scaleBandByConstEok at hb
    exact hb.1
  · by_cases h2 : a1 < 10
    · have k1 : ¬(a2 < 3) := by omega
      by_cases k2 : a2 < 10
      · simp [h1, h2, k1, k2, ScaleBand.pct]
      · by_cases k3 : a2 < 40 <;> simp [h1, h2, k1, k2, k3, ScaleBand.pct]
    · by_cases h3 : a1 < 40
      · have k1 : ¬(a2 < 3) := by omega
        have k2 : ¬(a2 < 10) := by omega
        by_cases k3 : a2 < 40 <;> simp [h1, h2, h3, k1, k2, k3, ScaleBand.pct]
      · have k1 : ¬(a2 < 3) := by omega
        have k2 : ¬(a2 < 10) := by omega
        have k3 : ¬(a2 < 40) := by omega
        simp [h1, h2, h3, k1, k2, k3, ScaleBand.pct]

theorem fine_reduction_le_base (baseWon : Nat) (b : ScaleBand) (hr : Bool) (d : Nat) (arr : Bool) :
    applyFineReductionWon baseWon b hr d arr ≤ baseWon := by
  unfold applyFineReductionWon
  split
  · omega
  · dsimp only
    omega

theorem fine_reduction_under100man_unchanged (baseWon : Nat) (b : ScaleBand)
    (hr : Bool) (d : Nat) (arr : Bool) (hlt : baseWon < 1000000) :
    applyFineReductionWon baseWon b hr d arr = baseWon := by
  simp [applyFineReductionWon, hlt]

theorem fine_reduction_floor_100man (baseWon : Nat) (b : ScaleBand)
    (hr : Bool) (d : Nat) (arr : Bool) (hge : 1000000 ≤ baseWon) :
    1000000 ≤ applyFineReductionWon baseWon b hr d arr := by
  unfold applyFineReductionWon
  have hnot : ¬(baseWon < 1000000) := by omega
  simp only [hnot, ↓reduceIte]
  omega

theorem fine_reduction_cap_50pct (baseWon : Nat) (b : ScaleBand)
    (hr : Bool) (d : Nat) (arr : Bool) (hge : 1000000 ≤ baseWon) :
    baseWon - baseWon / 2 ≤ applyFineReductionWon baseWon b hr d arr := by
  unfold applyFineReductionWon
  have hnot : ¬(baseWon < 1000000) := by omega
  simp only [hnot, ↓reduceIte]
  omega

/-- PEN-01 검증: 재량 감경 사유 미인정(false) 또는 체납(true)이면 규모 비감경(100%) 시 원금 그대로 유지. -/
theorem no_reason_or_arrears_blocks_discretionary_cut (baseWon d : Nat) :
    applyFineReductionWon baseWon .rate100 false d false = baseWon ∧
    applyFineReductionWon baseWon .rate100 true d true = baseWon := by
  have hmul : baseWon * 100 / 100 = baseWon := Nat.mul_div_cancel baseWon (by decide : 0 < 100)
  constructor
  · unfold applyFineReductionWon
    split
    · rfl
    · simp only [ScaleBand.pct, hmul, Nat.sub_self, Bool.false_and, Bool.false_eq_true,
        ↓reduceIte, Nat.mul_zero, Nat.zero_div, Nat.add_zero, Nat.zero_min, Nat.sub_zero]
      omega
  · unfold applyFineReductionWon
    split
    · rfl
    · simp only [ScaleBand.pct, hmul, Nat.sub_self, Bool.not_true, Bool.and_false, Bool.false_eq_true,
        ↓reduceIte, Nat.mul_zero, Nat.zero_div, Nat.add_zero, Nat.zero_min, Nat.sub_zero]
      omega

theorem serious_accident_forces_tier3 (prior : List Nat) :
    effectiveViolationTier prior true = 3 := by
  simp [effectiveViolationTier]

/-- PEN-P2-01 검증: 6년 전 1차(제외) + 2년 전 2차 1건([2])인 경우 횟수(1)가 아닌 최고차수(2)의 다음 차수인 3차 적용. -/
theorem highest_tier_not_count_witness :
    effectiveViolationTier [] false = 1 ∧
    effectiveViolationTier [1] false = 2 ∧
    effectiveViolationTier [2] false = 3 ∧
    effectiveViolationTier [1, 2] false = 3 := by
  decide

end Osh.Penalty.Structure
