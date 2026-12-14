import EnvFood.Core.Threshold

/-!
# 대기환경보전법 (`001773`) · 시행령 (`003302`) · 시행규칙 (`007038`) — 부과금·과징금·벌칙·과태료·별표 기준

- `@source` `KR:act:001773:20261210#35-4`, `#37-1`, `#37-2`, `#37-3`, `#89-0`, `#90-0`, `#91-0`, `#92-0`,
  `#93-0`, `#94-1`, `#94-2`, `#94-3`, `#94-4`, `#94-5`,
  `KR:decree:003302:20261210#13-0`, `#28-2`, `#60_3-2`, `#60_3-3`,
  `#byeolpyo-1_3`, `#byeolpyo-7`,
  `KR:rule:007038:20261210#14-0`, `#byeolpyo-7`
- 원문 파일: `domains/envfood/sources/envfood_key_articles.txt` 및 별표 원문 파일
- 법정 전제조건(AD-07 및 COS 검수 반영):
  - `법 제35조제4항`: 위반횟수 가중은 배출구별·위반행위 시점 이전 최근 2년(`excessChargeLookbackYears`) 기준, 상한 10배.
  - `법 제37조제1·2항`: 조업정지 대상 배출시설 + 공익상 현저한 지장 등 긍정요건 충족 AND 제2항 4개 배제사유 모두 비해당일 때만 과징금 갈음 가능.
    매출액이 없거나 산정이 곤란한 경우(`noRevenueOrHardToCompute = true`)에는 2억원 이하, 산정 가능 시 매출액 5% 이하.
  - `영 별표 1의3 비고`: 방지시설을 통과하기 전의 먼지·황산화물·질소산화물 연간 발생량 합계 기준.
  - `영 별표 7 비고`: 1·2·3지역 구분은 영 별표 4 비고 제2~4호 준용.
  - `규칙 별표 7`: 발령·해제·하향 전환 상태기계(PM10/PM2.5 2시간 지속 + 권역 평균 초과, O3 1시간 평균 `ppm×1000` ppb + 1개소 초과 발령 가능, 기상조건 고려).
  - `영 제60조의3제2·3항`: 과징금 통지 2년(법 제76조의5제2항에 따른 기간 종료일의 다음 날부터 기산), 납부 60일(통지일 기준) / 천재지변 등 사유 해소일로부터 30일.
-/

namespace EnvFood.Air.Standards

open EnvFood

/-- 법 제35조제4항 단서: 초과부과금 배출구별 최근 2년 위반횟수 가중 상한(10배). -/
def excessChargeMaxMultiplier : Nat := 10
def excessChargeLookbackYears : Nat := 2

/-- 법 제37조제1항·제2항: 조업정지 갈음 과징금 적용 가능 여부.
    제1항 긍정요건(제1항 각 호 배출시설 해당 ∧ 조업정지 대상 ∧ 공익 지장 등 사유) 충족 AND
    제2항 4개 배제사유(1호: 방지시설을 설치하지 않고 배출시설을 가동한 경우, 2호: 제31조① 위반으로 30일↑ 조업정지 대상, 3호: 개선명령 미이행, 4호: 직전 과징금 처분일부터 2년 경과 전 조업정지 재대상) 모두 비해당이어야 가능. -/
def airPenaltySurchargeEligible (isArt37ListedFacility : Bool) (hasSuspensionGround : Bool)
    (hasPublicInterestNeed : Bool) (operatedWithoutControlFacility : Bool)
    (art31Suspend30DaysPlus : Bool) (improvementUnmet : Bool)
    (reoffendBefore2YFromPriorSurcharge : Bool) : Bool :=
  isArt37ListedFacility && hasSuspensionGround && hasPublicInterestNeed &&
  !operatedWithoutControlFacility && !art31Suspend30DaysPlus &&
  !improvementUnmet && !reoffendBefore2YFromPriorSurcharge

/-- 법 제37조제1항: 조업정지 갈음 과징금 법정 상한(원).
    단서(`noRevenueOrHardToCompute = true` 또는 `revenueWon = 0`: 매출액이 없거나 산정 곤란) 시 200,000,000원, 양수 매출액 산정 가능 시 5%. -/
def airSurchargeCapWon (noRevenueOrHardToCompute : Bool) (revenueWon : Nat) : Nat :=
  if noRevenueOrHardToCompute = true ∨ revenueWon = 0 then 200000000 else (revenueWon * 5) / 100

/-- 법 제37조제3항: 기준 과징금의 2분의 1 범위 가감 후 제1항 법정 상한 적용(원). -/
def airSurchargeAdjustedWon (baseWon : Nat) (isAggravate : Bool) (adjPct : Nat)
    (capWon : Nat) : Nat :=
  let effPct := min adjPct 50
  let delta := (baseWon * effPct) / 100
  let raw := if isAggravate then baseWon + delta else baseWon - delta
  min raw capWon

/-- 영 제60조의3제2·3항: 자동차제작자 과징금 통지 기한(법 제76조의5② 기간 종료일 다음 날부터 2년) 및 납부 기한(통지일 60일 / 천재지변 등 사유 해소일 30일). -/
def autoMakerSurchargeNoticeYears : Nat := 2
def autoMakerSurchargePayDays : Nat := 60
def autoMakerSurchargeForceMajeureDays : Nat := 30

/-- 법 제89조~제93조 형사 벌칙 상한(징역: 월, 벌금: 만원). -/
structure AirCriminalTier where
  article : Nat
  maxPrisonMonths : Nat
  maxFineManwon : Nat
  deriving DecidableEq, Repr

/-- 제89조(7년/1억), 제90조(5년/5천만), 제91조(1년/1천만), 제92조(벌금 300만), 제93조(벌금 200만). -/
def airCriminalTiers : List AirCriminalTier :=
  [ ⟨89, 84, 10000⟩
  , ⟨90, 60, 5000⟩
  , ⟨91, 12, 1000⟩
  , ⟨92, 0, 300⟩
  , ⟨93, 0, 200⟩
  ]

/-- 법 제94조제1항~제5항: 과태료 5단계 법정 상한(만원): 500, 300, 200, 100, 50. -/
def airAdminFineCeilingsManwon : List Nat :=
  [500, 300, 200, 100, 50]

theorem air_criminal_prison_non_increasing :
    nonIncreasing (airCriminalTiers.map AirCriminalTier.maxPrisonMonths) = true := by
  decide

theorem air_criminal_fine_strictly_decreasing :
    strictlyDecreasing (airCriminalTiers.map AirCriminalTier.maxFineManwon) = true := by
  decide

theorem air_admin_fine_ceilings_strictly_decreasing :
    strictlyDecreasing airAdminFineCeilingsManwon = true := by
  decide

theorem air_surcharge_preconditions_and_exclusions (a b c d : Bool) :
    airPenaltySurchargeEligible false true true false false false false = false ∧
    airPenaltySurchargeEligible true false true false false false false = false ∧
    airPenaltySurchargeEligible true true false false false false false = false ∧
    airPenaltySurchargeEligible true true true true b c d = false ∧
    airPenaltySurchargeEligible true true true a true c d = false ∧
    airPenaltySurchargeEligible true true true a b true d = false ∧
    airPenaltySurchargeEligible true true true a b c true = false ∧
    airPenaltySurchargeEligible true true true false false false false = true := by
  simp [airPenaltySurchargeEligible]

theorem air_surcharge_adjusted_le_cap (baseWon adjPct capWon : Nat) (agg : Bool) :
    airSurchargeAdjustedWon baseWon agg adjPct capWon ≤ capWon := by
  unfold airSurchargeAdjustedWon
  exact Nat.min_le_right _ _

theorem air_surcharge_cap_fallback_200m (rev : Nat) :
    airSurchargeCapWon true rev = 200000000 ∧ airSurchargeCapWon false 0 = 200000000 := by
  simp [airSurchargeCapWon]

theorem air_surcharge_cap_5pct_le_revenue (rev : Nat) (hpos : 0 < rev) :
    airSurchargeCapWon false rev ≤ rev := by
  unfold airSurchargeCapWon
  have hne : rev ≠ 0 := by omega
  simp [hne]
  omega

/-- 영 별표 1의3: 대기배출사업장 1~5종 분류(방지시설 통과 전 먼지·황산화물·질소산화물 연간 발생량 합계, 톤).
    1종: 80톤 이상 / 2종: 20~80톤 미만 / 3종: 10~20톤 미만 / 4종: 2~10톤 미만 / 5종: 2톤 미만. -/
inductive AirFacilityClass where
  | class5
  | class4
  | class3
  | class2
  | class1
  deriving DecidableEq, Repr

/-- 영 별표 1의3 비고: 방지시설 통과 전 먼지·황산화물·질소산화물 연간 발생량 합산(톤). -/
def facilityTotalAnnualTons (dustPreControlTons soxPreControlTons noxPreControlTons : Nat) : Nat :=
  dustPreControlTons + soxPreControlTons + noxPreControlTons

/-- 영 별표 1의3 구간 조건(오름차순: 5종 → 4종 → 3종 → 2종 → 1종). -/
def facilityClassConds : List Cond :=
  [ [(.lt, 2)]
  , [(.ge, 2), (.lt, 10)]
  , [(.ge, 10), (.lt, 20)]
  , [(.ge, 20), (.lt, 80)]
  , [(.ge, 80)]
  ]

def classifyFacility (annualTons : Nat) : AirFacilityClass :=
  if annualTons < 2 then .class5
  else if annualTons < 10 then .class4
  else if annualTons < 20 then .class3
  else if annualTons < 80 then .class2
  else .class1

def classifyFacilityFromPollutants (dustTons soxTons noxTons : Nat) : AirFacilityClass :=
  classifyFacility (facilityTotalAnnualTons dustTons soxTons noxTons)

/-- 영 별표 7: 기본부과금 지역별 부과계수(×10 정수화: 1지역 1.5=15, 2지역 0.5=5, 3지역 1.0=10).
    비고: 지역 구분은 영 별표 4 비고 제2~4호 준용. -/
inductive AirChargeRegion where
  | region1
  | region2
  | region3
  deriving DecidableEq, Repr

def regionFactorTenths : AirChargeRegion → Nat
  | .region1 => 15
  | .region2 => 5
  | .region3 => 10

/-- 규칙 별표 7: 대기오염경보 발령·해제 기준.
    단위: PM10·PM2.5는 `㎍/㎥`, O3는 `ppb` (`ppm × 1000`, 즉 0.10ppm=100, 0.12ppm=120, 0.30ppm=300, 0.50ppm=500).
    전제: PM10·PM2.5는 시간당 평균농도 2시간 이상 지속(비고 1: 권역 평균 초과 시 발령 가능),
    O3는 1시간당 평균농도 기준(비고 2: 측정소 1개소라도 초과 시 발령 가능), 기상조건 고려. -/
def pm10AdvisoryIssue : Nat := 150
def pm10AdvisoryClear : Nat := 100
def pm10WarningIssue : Nat := 300
def pm10WarningToAdv : Nat := 150

def pm25AdvisoryIssue : Nat := 75
def pm25AdvisoryClear : Nat := 35
def pm25WarningIssue : Nat := 150
def pm25WarningToAdv : Nat := 75

def o3AdvisoryIssuePpb : Nat := 120
def o3AdvisoryClearPpb : Nat := 100
def o3WarningIssuePpb : Nat := 300
def o3SevereIssuePpb : Nat := 500

def pm10IssueConds : List Cond :=
  [[(.lt, 150)], [(.ge, 150), (.lt, 300)], [(.ge, 300)]]

def pm25IssueConds : List Cond :=
  [[(.lt, 75)], [(.ge, 75), (.lt, 150)], [(.ge, 150)]]

def o3IssueConds : List Cond :=
  [[(.lt, 120)], [(.ge, 120), (.lt, 300)], [(.ge, 300), (.lt, 500)], [(.ge, 500)]]

inductive AlertLevel where
  | none
  | advisory
  | warning
  | severe
  deriving DecidableEq, Repr

/-- 신규 발령 판정(PM10: 기상조건 고려 ∧ 2시간 이상 지속). -/
def pm10AlertLevel (ugPerM3 : Nat) (durationHours : Nat) (meteorologyReviewed : Bool) : AlertLevel :=
  if meteorologyReviewed = false ∨ durationHours < 2 then .none
  else if 300 ≤ ugPerM3 then .warning
  else if 150 ≤ ugPerM3 then .advisory
  else .none

/-- 신규 발령 판정(PM2.5: 기상조건 고려 ∧ 2시간 이상 지속). -/
def pm25AlertLevel (ugPerM3 : Nat) (durationHours : Nat) (meteorologyReviewed : Bool) : AlertLevel :=
  if meteorologyReviewed = false ∨ durationHours < 2 then .none
  else if 150 ≤ ugPerM3 then .warning
  else if 75 ≤ ugPerM3 then .advisory
  else .none

/-- 신규 발령 판정(O3, `air_rul_292735_bp7.txt:29-41` 본표 기준: 1시간 평균 농도 `ppb`, 기상조건 고려, "이상" `≥`).
    참고: 비고 2(`:47-48`) 단일 측정소 발령 가능 요건은 원문이 "초과"(`>`)이므로 `o3AnyStationExceedsLevel`에서 엄격 부등호로 분리 모델링. -/
def o3AlertLevel (maxStationPpb : Nat) (meteorologyReviewed : Bool) : AlertLevel :=
  if !meteorologyReviewed then .none
  else if 500 ≤ maxStationPpb then .severe
  else if 300 ≤ maxStationPpb then .warning
  else if 120 ≤ maxStationPpb then .advisory
  else .none

/-- 규칙 별표 7 상태 전이(PM10): 기존 발령 상태 유지·상향·하향(경보→주의보 150 미만)·해제(주의보→해제 100 미만). -/
def pm10NextAlertLevel (current : AlertLevel) (ugPerM3 : Nat) (durationHours : Nat)
    (meteorologyReviewed : Bool) : AlertLevel :=
  match current with
  | .none => pm10AlertLevel ugPerM3 durationHours meteorologyReviewed
  | .advisory =>
      if meteorologyReviewed = true ∧ 2 ≤ durationHours ∧ 300 ≤ ugPerM3 then .warning
      else if meteorologyReviewed = true ∧ ugPerM3 < 100 then .none
      else .advisory
  | .warning | .severe =>
      if meteorologyReviewed = true ∧ ugPerM3 < 150 then .advisory
      else .warning

/-- 규칙 별표 7 상태 전이(PM2.5): 기존 발령 상태 유지·상향·하향(경보→주의보 75 미만)·해제(주의보→해제 35 미만). -/
def pm25NextAlertLevel (current : AlertLevel) (ugPerM3 : Nat) (durationHours : Nat)
    (meteorologyReviewed : Bool) : AlertLevel :=
  match current with
  | .none => pm25AlertLevel ugPerM3 durationHours meteorologyReviewed
  | .advisory =>
      if meteorologyReviewed = true ∧ 2 ≤ durationHours ∧ 150 ≤ ugPerM3 then .warning
      else if meteorologyReviewed = true ∧ ugPerM3 < 35 then .none
      else .advisory
  | .warning | .severe =>
      if meteorologyReviewed = true ∧ ugPerM3 < 75 then .advisory
      else .warning

/-- 규칙 별표 7 상태 전이(O3, `ppb`, 원문 직접 전환 규칙만 적용):
    주의보 100 미만 해제 / 경보 120 이상 300 미만 주의보 전환 / 중대경보 300 이상 500 미만 경보 전환.
    (원문에 명시되지 않은 다단계 직접 건너뛰기 전환은 수행하지 않음.) -/
def o3NextAlertLevel (current : AlertLevel) (maxStationPpb : Nat)
    (meteorologyReviewed : Bool) : AlertLevel :=
  match current with
  | .none => o3AlertLevel maxStationPpb meteorologyReviewed
  | .advisory =>
      if !meteorologyReviewed then .advisory
      else if 500 ≤ maxStationPpb then .severe
      else if 300 ≤ maxStationPpb then .warning
      else if maxStationPpb < 100 then .none
      else .advisory
  | .warning =>
      if !meteorologyReviewed then .warning
      else if 500 ≤ maxStationPpb then .severe
      else if 120 ≤ maxStationPpb ∧ maxStationPpb < 300 then .advisory
      else .warning
  | .severe =>
      if !meteorologyReviewed then .severe
      else if 300 ≤ maxStationPpb ∧ maxStationPpb < 500 then .warning
      else .severe

/-- 규칙 별표 7 비고 1·2: 권역 평균 초과(PM10/PM2.5 각 단계) 및 단일 측정소 초과(O3 각 단계) 발령 가능 조건. -/
def pm10RegionAvgExceedsLevel (lvl : AlertLevel) (regionAvgUg : Nat) : Bool :=
  match lvl with
  | .advisory => decide (pm10AdvisoryIssue < regionAvgUg)
  | .warning => decide (pm10WarningIssue < regionAvgUg)
  | _ => false

def pm25RegionAvgExceedsLevel (lvl : AlertLevel) (regionAvgUg : Nat) : Bool :=
  match lvl with
  | .advisory => decide (pm25AdvisoryIssue < regionAvgUg)
  | .warning => decide (pm25WarningIssue < regionAvgUg)
  | _ => false

/-- 규칙 별표 7 비고 2(`air_rul_292735_bp7.txt:47-48`):
    1개소라도 발령기준을 "초과"(`>`)하면 발령 가능. 본표의 "이상"(`≥`, `o3AlertLevel`)과 원문 문언 차이를 그대로 보존. -/
def o3AnyStationExceedsLevel (lvl : AlertLevel) (stationReadingsPpb : List Nat) : Bool :=
  let thr := match lvl with
    | .advisory => o3AdvisoryIssuePpb
    | .warning => o3WarningIssuePpb
    | .severe => o3SevereIssuePpb
    | .none => 0
  match lvl with
  | .none => false
  | _ => stationReadingsPpb.any (fun v => decide (thr < v))

theorem air_facility_class_tiles : Cond.tiles facilityClassConds = true := by
  decide

theorem air_facility_class_exactly_one (tons : Nat) :
    (facilityClassConds.filter (fun c => Cond.holds c tons)).length = 1 :=
  Cond.tiles_exactly_one facilityClassConds air_facility_class_tiles tons

theorem air_facility_pollutant_sum_classifies :
    classifyFacilityFromPollutants 30 30 20 = .class1 ∧
    classifyFacilityFromPollutants 10 5 4 = .class3 ∧
    classifyFacilityFromPollutants 0 1 0 = .class5 := by
  decide

theorem air_region_factors_ordered :
    regionFactorTenths .region2 < regionFactorTenths .region3 ∧
    regionFactorTenths .region3 < regionFactorTenths .region1 := by
  decide

theorem air_alert_conds_all_tile :
    Cond.tiles pm10IssueConds = true ∧
    Cond.tiles pm25IssueConds = true ∧
    Cond.tiles o3IssueConds = true := by
  decide

theorem air_alert_hysteresis_clear_lt_issue :
    pm10AdvisoryClear < pm10AdvisoryIssue ∧
    pm10WarningToAdv < pm10WarningIssue ∧
    pm25AdvisoryClear < pm25AdvisoryIssue ∧
    pm25WarningToAdv < pm25WarningIssue ∧
    o3AdvisoryClearPpb < o3AdvisoryIssuePpb ∧
    o3AdvisoryIssuePpb < o3WarningIssuePpb ∧
    o3WarningIssuePpb < o3SevereIssuePpb := by
  decide

theorem air_pm_requires_two_hours_duration (ug : Nat) (met : Bool) :
    pm10AlertLevel ug 1 met = .none ∧ pm25AlertLevel ug 1 met = .none := by
  cases met <;> simp [pm10AlertLevel, pm25AlertLevel]

theorem air_pm10_hysteresis_hold_and_clear :
    pm10NextAlertLevel .advisory 120 1 true = .advisory ∧
    pm10NextAlertLevel .advisory 99 1 true = .none ∧
    pm10NextAlertLevel .warning 149 1 true = .advisory ∧
    pm10NextAlertLevel .warning 200 1 true = .warning := by
  decide

theorem air_o3_downgrade_transitions :
    o3NextAlertLevel .severe 400 true = .warning ∧
    o3NextAlertLevel .severe 200 true = .severe ∧
    o3NextAlertLevel .warning 200 true = .advisory ∧
    o3NextAlertLevel .warning 110 true = .warning ∧
    o3NextAlertLevel .advisory 110 true = .advisory ∧
    o3NextAlertLevel .advisory 99 true = .none ∧
    o3AnyStationExceedsLevel .advisory [80, 121, 90] = true ∧
    o3AnyStationExceedsLevel .advisory [80, 120, 90] = false ∧
    o3AnyStationExceedsLevel .severe [499, 501] = true ∧
    pm25RegionAvgExceedsLevel .warning 151 = true := by
  decide

/-- 규칙 별표 7 원문 구분 증명(`air_rul_292735_bp7.txt:29-31, 47-48`):
    정확히 0.12ppm(120ppb)에서 본표 발령기준은 "이상"(≥)이므로 `o3AlertLevel 120 true = .advisory`이고,
    비고 2 단일 측정소 발령 가능 기준은 "초과"(>)이므로 `o3AnyStationExceedsLevel .advisory [120] = false`,
    121ppb부터 `true`가 된다(300/500ppb 경계도 동일하게 보존). -/
theorem o3_120ppb_table_vs_note2_boundary :
    o3AlertLevel 120 true = .advisory ∧
    o3AnyStationExceedsLevel .advisory [120] = false ∧
    o3AnyStationExceedsLevel .advisory [121] = true ∧
    o3AlertLevel 300 true = .warning ∧
    o3AnyStationExceedsLevel .warning [300] = false ∧
    o3AnyStationExceedsLevel .warning [301] = true ∧
    o3AlertLevel 500 true = .severe ∧
    o3AnyStationExceedsLevel .severe [500] = false ∧
    o3AnyStationExceedsLevel .severe [501] = true := by
  decide

theorem air_automaker_force_majeure_le_normal :
    autoMakerSurchargeForceMajeureDays < autoMakerSurchargePayDays := by
  decide

end EnvFood.Air.Standards
