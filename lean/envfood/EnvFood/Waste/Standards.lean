import EnvFood.Core.Threshold

/-!
# 폐기물관리법 (`001771`) · 시행령 (`005353`) · 시행규칙 (`008567`) — 허가기한·과징금·벌칙·과태료·유효기간 기준

- `@source` `KR:act:001771:20261112#25-3`, `#25-4`, `#25-12`, `#28-1`, `#28-2`, `#28-5`,
  `#63-0`, `#64-0`, `#65-0`, `#66-0`, `#67-0`, `#68-1`, `#68-2`, `#68-3`,
  `KR:decree:005353:20261112#10_2-0`, `#11-1`, `#11-2`, `#11-4`,
  `#byeolpyo-5_3`
- 원문 파일: `domains/envfood/sources/envfood_key_articles.txt` 및 `domains/envfood/sources/waste_dec_291813_bp5_3.txt`
- 법정 전제조건(AD-07 및 COS 검수 반영):
  - `법 제25조제3·4항`: 기본 허가신청 기한 축(`WasteFacilityNeed`: 시설 설치 필요성 6/24/36개월)과
    부득이한 사유 연장 상한 축(`WasteExtensionTrack`: 업종별 6/12/24개월)을 독립 분리.
  - `법 제28조제1·2·5항` + `영 제11조①④`: 영업정지 대상 + 제1항 각 호 공익 사유 충족 AND
    제5항 배제사유(제27조② 1·14·18호, 직전 과징금 부과처분일로부터 **2년이 경과하기 전** 재처분) 비해당 시 과징금 갈음 가능.
    매출액은 영업정지 대상 업종 매출 한정(직전 3년 / 3년 미만 환산 / 당해연도 환산), 무매출·산정곤란 시 1억원 이하, ±1/2 가감(상한 준수).
  - `영 별표 5의3`: 7개 업종 기본 5년, 유효기간 중 이 법 위반 행정처분(과징금 포함, 과태료 제외) 및 벌금 이상 형 선고 없을 시 2년 연장(7년);
    비고 가~사목(2008년 이전 상·하반기 구분 포함) 기산일 산출; 제3호 통합환경관리법 검토일 만료 간주 특례 우선 적용.
-/

namespace EnvFood.Waste.Standards

open EnvFood

/-- 법 제25조제3항: 적합통보 후 허가신청 기본기한 축(시설 설치 필요성 및 수집·운반업 기준, 월). -/
inductive WasteFacilityNeed where
  /-- 폐기물 수집ㆍ운반업: 6개월 -/
  | collectionTransport
  /-- 일반 폐기물처리업(소각·매립시설 불필요): 24개월(2년) -/
  | standardNoIncineratorOrLandfill
  /-- 소각시설·매립시설 설치가 필요한 경우: 36개월(3년) -/
  | requiresIncineratorOrLandfill
  deriving DecidableEq, Repr

/-- 법 제25조제4항: 부득이한 사유로 인한 허가신청 기한 연장 상한 축(업종 기준, 월). -/
inductive WasteExtensionTrack where
  /-- 폐기물 수집ㆍ운반업: 최대 6개월 -/
  | collectionTransport
  /-- 일반 폐기물처리업: 최대 12개월(1년) -/
  | generalProcessing
  /-- 폐기물 최종처분업·종합처분업: 최대 24개월(2년) -/
  | finalOrComprehensiveDisposal
  deriving DecidableEq, Repr

def permitBaseMonths : WasteFacilityNeed → Nat
  | .collectionTransport => 6
  | .standardNoIncineratorOrLandfill => 24
  | .requiresIncineratorOrLandfill => 36

def permitMaxExtensionMonths : WasteExtensionTrack → Nat
  | .collectionTransport => 6
  | .generalProcessing => 12
  | .finalOrComprehensiveDisposal => 24

/-- 법 제25조제3·4항: 수집·운반업(제5항제1호)은 양 축 모두 수집·운반업으로만 짝지어지며,
    그 밖의 폐기물처리업(제5항제2~7호)은 시설 설치 필요성(24/36개월)과 비수집·운반 연장 축(12/24개월)을 조합한다. -/
def permitComboValid : WasteFacilityNeed → WasteExtensionTrack → Bool
  | .collectionTransport, .collectionTransport => true
  | .collectionTransport, _ => false
  | _, .collectionTransport => false
  | .standardNoIncineratorOrLandfill, .generalProcessing => true
  | .standardNoIncineratorOrLandfill, .finalOrComprehensiveDisposal => true
  | .requiresIncineratorOrLandfill, .generalProcessing => true
  | .requiresIncineratorOrLandfill, .finalOrComprehensiveDisposal => true

def permitTotalMaxMonths (need : WasteFacilityNeed) (track : WasteExtensionTrack) : Option Nat :=
  if permitComboValid need track then
    some (permitBaseMonths need + permitMaxExtensionMonths track)
  else
    none

/-- 법 제25조제12항: 변경신고 수리 통지 기한(일): 20일 이내. -/
def changeReportNoticeDays : Nat := 20

/-- 영 제11조제1항: 과징금 기준 매출액 산정 경로(영업정지 대상 폐기물처리업 매출액 한정). -/
inductive WasteRevenueCalcBasis where
  /-- 직전 3개 사업연도 연평균 매출액(본문) -/
  | prior3Years (avgAnnualWon : Nat)
  /-- 1월 1일 현재 사업 개시 3년 미만: 개시일~직전 말일 연평균 환산(단서 전단) -/
  | under3YearsAnnualized (annualizedWon : Nat)
  /-- 당해 사업연도 개시: 개시일~위반행위일 연매출 환산(단서 후단) -/
  | currentYearAnnualized (annualizedWon : Nat)
  deriving DecidableEq, Repr

def surchargeAvgRevenueYears : Nat := 3

def effectiveWasteRevenueWon (isSuspensionTargetBiz : Bool) (basis : WasteRevenueCalcBasis) : Nat :=
  if !isSuspensionTargetBiz then 0
  else match basis with
    | .prior3Years w => w
    | .under3YearsAnnualized w => w
    | .currentYearAnnualized w => w

/-- 법 제28조제1·5항: 과징금 갈음 가능 여부.
    제1항 긍정요건(영업정지 대상 ∧ 제1항 각 호 공익 사유) 충족 AND
    제5항 배제사유(제27조② 1·14·18호, 과징금 처분 후 2년 경과 전 재처분) 비해당이어야 가능. -/
def wasteSurchargeEligible (hasSuspensionGround : Bool) (hasPublicInterestNeed : Bool)
    (isExcludedViolation : Bool) (reoffendBefore2YElapsed : Bool) : Bool :=
  hasSuspensionGround && hasPublicInterestNeed && !isExcludedViolation && !reoffendBefore2YElapsed

/-- 법 제28조제1항·영 제11조제2항: 과징금 법정 상한(원; 단서 무매출(`avgRevenueWon = 0`) 또는 산정곤란 시 100,000,000원, 양수 매출액 산정 가능 시 5%). -/
def wasteSurchargeCapWon (noRevenueOrHardToCompute : Bool) (avgRevenueWon : Nat) : Nat :=
  if noRevenueOrHardToCompute = true ∨ avgRevenueWon = 0 then 100000000 else (avgRevenueWon * 5) / 100

/-- 법 제28조제2항 + 영 제11조제4항: 과징금의 2분의 1 범위 가중·감경 후 법정 상한 적용(원). -/
def wasteSurchargeAdjustedWon (baseWon : Nat) (isAggravate : Bool) (adjPct : Nat)
    (capWon : Nat) : Nat :=
  let effPct := min adjPct 50
  let delta := (baseWon * effPct) / 100
  let raw := if isAggravate then baseWon + delta else baseWon - delta
  min raw capWon

/-- 법 제63조~제66조 형사 벌칙 상한(징역: 월, 벌금: 만원). -/
structure WasteCriminalTier where
  article : Nat
  maxPrisonMonths : Nat
  maxFineManwon : Nat
  deriving DecidableEq, Repr

/-- 제63조(7년/7천만), 제64조(5년/5천만), 제65조(3년/3천만), 제66조(2년/2천만). -/
def wasteCriminalTiers : List WasteCriminalTier :=
  [ ⟨63, 84, 7000⟩
  , ⟨64, 60, 5000⟩
  , ⟨65, 36, 3000⟩
  , ⟨66, 24, 2000⟩
  ]

/-- 법 제67조 양벌규정: 법인·개인의 업무에 관한 제63~66조 위반 시 해당 조문 벌금형 적용(상당한 주의·감독 시 면책=0). -/
def art67CorporateFineCapManwon (tier : WasteCriminalTier) (hasDueDiligence : Bool) : Nat :=
  if hasDueDiligence then 0 else tier.maxFineManwon

/-- 법 제68조제1항~제3항: 과태료 3단계 법정 상한(만원): 1000, 300, 100. -/
def wasteAdminFineCeilingsManwon : List Nat :=
  [1000, 300, 100]

theorem waste_permit_base_strictly_ordered :
    permitBaseMonths .collectionTransport < permitBaseMonths .standardNoIncineratorOrLandfill ∧
    permitBaseMonths .standardNoIncineratorOrLandfill < permitBaseMonths .requiresIncineratorOrLandfill := by
  decide

theorem waste_permit_extension_strictly_ordered :
    permitMaxExtensionMonths .collectionTransport < permitMaxExtensionMonths .generalProcessing ∧
    permitMaxExtensionMonths .generalProcessing < permitMaxExtensionMonths .finalOrComprehensiveDisposal := by
  decide

theorem waste_permit_totals_witness :
    permitTotalMaxMonths .collectionTransport .collectionTransport = some 12 ∧
    permitTotalMaxMonths .standardNoIncineratorOrLandfill .generalProcessing = some 36 ∧
    permitTotalMaxMonths .standardNoIncineratorOrLandfill .finalOrComprehensiveDisposal = some 48 ∧
    permitTotalMaxMonths .requiresIncineratorOrLandfill .generalProcessing = some 48 ∧
    permitTotalMaxMonths .requiresIncineratorOrLandfill .finalOrComprehensiveDisposal = some 60 := by
  decide

theorem waste_permit_invalid_combos_rejected :
    permitTotalMaxMonths .collectionTransport .finalOrComprehensiveDisposal = none ∧
    permitTotalMaxMonths .collectionTransport .generalProcessing = none ∧
    permitTotalMaxMonths .requiresIncineratorOrLandfill .collectionTransport = none ∧
    permitTotalMaxMonths .standardNoIncineratorOrLandfill .collectionTransport = none := by
  decide

theorem waste_criminal_prison_strictly_decreasing :
    strictlyDecreasing (wasteCriminalTiers.map WasteCriminalTier.maxPrisonMonths) = true := by
  decide

theorem waste_criminal_fine_strictly_decreasing :
    strictlyDecreasing (wasteCriminalTiers.map WasteCriminalTier.maxFineManwon) = true := by
  decide

theorem waste_criminal_fine_ratio_1000_per_year :
    wasteCriminalTiers.all (fun t => decide (t.maxFineManwon * 12 = t.maxPrisonMonths * 1000)) = true := by
  decide

theorem waste_admin_fine_ceilings_strictly_decreasing :
    strictlyDecreasing wasteAdminFineCeilingsManwon = true := by
  decide

theorem waste_surcharge_preconditions_and_exclusions (a b : Bool) :
    wasteSurchargeEligible false true false false = false ∧
    wasteSurchargeEligible true false false false = false ∧
    wasteSurchargeEligible true true true b = false ∧
    wasteSurchargeEligible true true a true = false ∧
    wasteSurchargeEligible true true false false = true := by
  simp [wasteSurchargeEligible]

theorem waste_surcharge_cap_fallback_100m (rev : Nat) :
    wasteSurchargeCapWon true rev = 100000000 ∧ wasteSurchargeCapWon false 0 = 100000000 := by
  simp [wasteSurchargeCapWon]

theorem waste_surcharge_adjusted_le_cap (baseWon adjPct capWon : Nat) (agg : Bool) :
    wasteSurchargeAdjustedWon baseWon agg adjPct capWon ≤ capWon := by
  unfold wasteSurchargeAdjustedWon
  exact Nat.min_le_right _ _

/-- 영 별표 5의3 제1호: 폐기물처리업 7개 업종(법 제25조제5항 각 호) 적합성확인 기본 유효기간(5년). -/
inductive WasteBusinessType where
  | collectionTransport
  | intermediateDisposal
  | finalDisposal
  | comprehensiveDisposal
  | intermediateRecycling
  | finalRecycling
  | comprehensiveRecycling
  deriving DecidableEq, Repr

def allWasteBusinessTypes : List WasteBusinessType :=
  [ .collectionTransport
  , .intermediateDisposal
  , .finalDisposal
  , .comprehensiveDisposal
  , .intermediateRecycling
  , .finalRecycling
  , .comprehensiveRecycling
  ]

def suitabilityBaseYears : WasteBusinessType → Nat
  | _ => 5

/-- 영 별표 5의3 제2호: 유효기간 중 이 법 위반 처분·선고 유형 분류. -/
inductive WasteSanctionKind where
  /-- 위반 이력 없음 -/
  | none
  /-- 과태료 부과처분만 있음 (제2호 괄호 단서: 행정처분에서 제외) -/
  | adminFineOnly
  /-- 행정처분(과징금 부과처분 포함, 과태료 제외) -/
  | adminSanctionOrSurcharge
  /-- 벌금 이상의 형 선고 -/
  | criminalFineOrMore
  deriving DecidableEq, Repr

/-- 영 별표 5의3 제2호: 적합성확인 유효기간 연장 배제 사유 해당 여부. -/
def blocksSuitabilityExtension : WasteSanctionKind → Bool
  | .none => false
  | .adminFineOnly => false
  | .adminSanctionOrSurcharge => true
  | .criminalFineOrMore => true

/-- 영 별표 5의3 제1·2호: 유효기간 중 이 법 위반 행정처분(과징금 포함, 과태료 제외) 및 벌금 이상 형 선고 이력이 없으면 2년 연장(5→7년). -/
def suitabilityEffectiveYears (b : WasteBusinessType) (records : List WasteSanctionKind) : Nat :=
  let base := suitabilityBaseYears b
  if records.any blocksSuitabilityExtension then base else base + 2

/-- 영 별표 5의3 비고 가~사목: 최초 적합성확인 유효기간 기산일 산정 허가연도 구간 분할. -/
def suitabilityPermitYearConds : List Cond :=
  [ [(.le, 2008)]
  , [(.ge, 2009), (.le, 2013)]
  , [(.ge, 2014), (.le, 2018)]
  , [(.ge, 2019), (.le, 2022)]
  , [(.ge, 2023), (.le, 2023)]
  , [(.ge, 2024)]
  ]

/-- 영 별표 5의3 비고 가~사목: 최초 적합성확인 유효기간 기산일 `(연, 월, 일)` 산출.
    가목: 2008년 이전 1~6월 → 2020-07-01 / 나~사목: 해당 기준연도의 허가 분기 다음 분기 첫째 달 1일. -/
def firstSuitabilityStartDate (permitYear permitMonth : Nat) : Nat × Nat × Nat :=
  if permitYear ≤ 2008 ∧ permitMonth ≤ 6 then
    (2020, 7, 1)
  else
    let baseYear :=
      if permitYear ≤ 2008 then 2020
      else if permitYear ≤ 2013 then 2021
      else if permitYear ≤ 2018 then 2022
      else if permitYear ≤ 2022 then 2023
      else if permitYear = 2023 then 2024
      else permitYear
    if permitMonth ≤ 3 then (baseYear, 4, 1)
    else if permitMonth ≤ 6 then (baseYear, 7, 1)
    else if permitMonth ≤ 9 then (baseYear, 10, 1)
    else (baseYear + 1, 1, 1)

def isLeapYear (y : Nat) : Bool :=
  (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)

def daysInMonth (y m : Nat) : Nat :=
  match m with
  | 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31
  | 4 | 6 | 9 | 11 => 30
  | 2 => if isLeapYear y then 29 else 28
  | _ => 30

/-- 만료일 계산용 전일 산정: 법 제25조의3④("만료된 날의 다음날부터 기산")에 따라 다음 기산일 하루 전이 유효기간 만료일. -/
def prevDay (y m d : Nat) : Nat × Nat × Nat :=
  if d > 1 then (y, m, d - 1)
  else if m ≤ 1 then (y - 1, 12, 31)
  else (y, m - 1, daysInMonth y (m - 1))

/-- 영 별표 5의3 제3호: 「환경오염시설의 통합관리에 관한 법률」 제9조① 전단 검토 대상이면 해당 검토일을 만료일로 간주.
    그 밖의 경우 법 제25조의3④에 따라 기산일 + 유효기간의 전일(예: 2020-07-01 + 7년 → 2027-06-30)이 만료일. -/
def suitabilityExpiryDate (startDate : Nat × Nat × Nat) (effectiveYears : Nat)
    (isIntegratedEnvActTarget : Bool) (integratedReviewDate : Nat × Nat × Nat) :
    Nat × Nat × Nat :=
  if isIntegratedEnvActTarget then integratedReviewDate
  else prevDay (startDate.1 + effectiveYears) startDate.2.1 startDate.2.2

theorem bp5_3_all_seven_types_base_5_years :
    allWasteBusinessTypes.length = 7 ∧
    allWasteBusinessTypes.all (fun b => decide (suitabilityBaseYears b = 5)) = true := by
  decide

theorem bp5_3_clean_or_admin_fine_only_extends_to_7 (b : WasteBusinessType) :
    suitabilityEffectiveYears b [] = 7 ∧
    suitabilityEffectiveYears b [.none] = 7 ∧
    suitabilityEffectiveYears b [.adminFineOnly] = 7 := by
  cases b <;> decide

theorem bp5_3_sanction_or_crime_blocks_extension (b : WasteBusinessType) :
    suitabilityEffectiveYears b [.adminSanctionOrSurcharge] = 5 ∧
    suitabilityEffectiveYears b [.criminalFineOrMore] = 5 ∧
    suitabilityEffectiveYears b [.adminFineOnly, .adminSanctionOrSurcharge] = 5 := by
  cases b <;> decide

theorem bp5_3_permit_year_tiles : Cond.tiles suitabilityPermitYearConds = true := by
  decide

theorem bp5_3_permit_year_exactly_one (yr : Nat) :
    (suitabilityPermitYearConds.filter (fun c => Cond.holds c yr)).length = 1 :=
  Cond.tiles_exactly_one suitabilityPermitYearConds bp5_3_permit_year_tiles yr

theorem bp5_3_start_date_and_integrated_override_witness :
    firstSuitabilityStartDate 2005 3 = (2020, 7, 1) ∧
    firstSuitabilityStartDate 2005 8 = (2020, 10, 1) ∧
    firstSuitabilityStartDate 2012 11 = (2022, 1, 1) ∧
    firstSuitabilityStartDate 2024 5 = (2024, 7, 1) ∧
    suitabilityExpiryDate (2020, 7, 1) 7 true (2025, 12, 31) = (2025, 12, 31) ∧
    suitabilityExpiryDate (2020, 7, 1) 7 false (2025, 12, 31) = (2027, 6, 30) ∧
    suitabilityExpiryDate (2022, 1, 1) 5 false (2025, 12, 31) = (2026, 12, 31) ∧
    suitabilityExpiryDate (2020, 10, 1) 5 false (2025, 12, 31) = (2025, 9, 30) ∧
    suitabilityExpiryDate (2024, 4, 1) 5 false (2025, 12, 31) = (2029, 3, 31) := by
  decide

theorem waste_surcharge_cap_5pct_le_revenue (rev : Nat) (hpos : 0 < rev) :
    wasteSurchargeCapWon false rev ≤ rev := by
  unfold wasteSurchargeCapWon
  have hne : rev ≠ 0 := by omega
  simp [hne]
  omega

end EnvFood.Waste.Standards
