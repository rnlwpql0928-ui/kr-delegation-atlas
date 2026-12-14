import EnvFood.Core.Threshold

/-!
# 중대재해 처벌 등에 관한 법률 (`013993`) · 시행령 (`014159`) — 적용범위·요건·처벌·양벌·배상·전담조직·과태료 문턱

- `@source` `KR:act:013993:20220127#2-0`, `#3-0`, `#6-1`, `#6-2`, `#6-3`, `#7-0`, `#8-2`,
  `#10-1`, `#10-2`, `#11-0`, `#15-1`,
  `KR:decree:014159:20251001#3-0`, `#4-0`, `#5-2`, `#6-1`, `#6-4`, `#6-5`, `#6-6`, `#7-0`, `#8-0`, `#10-0`, `#13-0`,
  `#byeolpyo-4`
- 원문 파일: `domains/envfood/sources/envfood_key_articles.txt` 및 `domains/envfood/sources/sap_dec_277417_bp4.txt`
- 법정 전제조건(AD-07 및 COS 검수 반영):
  - `법 제2조제2호`: 「산업안전보건법」 제2조제1호에 따른 산업재해(`isOshActIndustrial = true`) 전제 + 동일 사고 6개월↑ 부상 2명↑ / 동일 유해요인 1년 내 영 별표 1 직업성 질병자 3명↑.
  - `법 제2조제3호`: 특정 원료·제조물, 공중이용시설·공중교통수단의 설계·제조·설치·관리상 결함을 원인으로 발생한 재해(`hasDefectCausalLink = true`) ∧ 중대산업재해 비해당(`isIndustrial = false`).
  - `법 제2조제4호 단서`: 소상공인 영업장·소규모 제외시설(`isExcludedByProviso = true`)은 공중이용시설에서 제외.
  - `법 제3조`: 상시근로자 5명 미만인 사업 또는 사업장의 사업주(개인사업주 한정) 또는 경영책임자등에게는 제2장 적용 제외.
  - `법 제6조제1항·제10조제1항`: 법정 안전·보건 확보의무 위반으로 사망에 이르게 한 경우(`dutyBreachCausedAccident = true`) 1년 이상 징역 또는 10억원 이하 벌금, **징역과 벌금 병과 가능**(`deathPenaltyMayCumulate = true`).
  - `법 제6조제3항`: 제1항 또는 제2항 형 확정 후 5년 이내 재범 시 2분의 1까지 가중(제10조에는 동일 재범 가중 조항 부재).
  - `법 제7조·제11조·제15조제1항 단서`: 상당한 주의·감독 면책 단서는 **법인 또는 기관**(`isEntity = true`)에 적용.
  - `영 제4조제2호`: 산안법 인력 총 3명 이상 ∧ (상시근로자 500명 이상 ∨ 시공능력 순위 상위 200위 이내 건설사업자); 신규 상위 200위 편입 시 공시 다음 연도 1월 1일까지 설치 특례.
  - `영 제4조·제5조·제8조`: 반기 1회 이상 점검(`satisfiesSemiAnnualCheck h1 h2`: 상·하반기 각 1회 이상, 연간 합계 2회와 구별).
  - `영 제13조`: 서면 보관 5년 의무에서 「소상공인기본법」 제2조 소상공인 제외(`isSmallBusiness = false`).
  - `영 별표 4`: 최근 1년(과태료 부과처분일~이후 동일 위반행위 적발일) 최고 부과차수의 다음 차수; 규모별 감경(상시근로자 50명 미만 또는 건설공사 50억원 미만) 후 재량 감경(법정 4사유 + 미체납) 순차 적용.
-/

namespace EnvFood.Sapa.Rules

open EnvFood

/-- 법 제3조: 제2장(중대산업재해) 적용 대상 여부(상시근로자 5명 이상). -/
def ch2Applies (workers : Nat) : Bool :=
  decide (5 ≤ workers)

/-- 법 제3조 상시근로자 구간 분할표: [0, 5) 적용제외, [5, ∞) 적용대상. -/
def ch2WorkerConds : List Cond :=
  [[(.lt, 5)], [(.ge, 5)]]

/-- 법 제2조제2호: 중대산업재해 요건.
    전제: 산안법 제2조제1호 산업재해(`isOshActIndustrial = true`) + 사망 1명↑ ∨ 동일사고 6개월↑ 치료 부상 2명↑ ∨ 동일유해요인 1년내 영 별표 1 직업성질병 3명↑. -/
def isSeriousIndustrialAccident (isOshActIndustrial : Bool) (deaths : Nat)
    (sameAccidentInjured6mPlus : Nat) (sameHazardBp1Disease1Y : Nat) : Bool :=
  isOshActIndustrial &&
  (decide (1 ≤ deaths) || decide (2 ≤ sameAccidentInjured6mPlus) || decide (3 ≤ sameHazardBp1Disease1Y))

/-- 법 제2조제3호: 중대시민재해 요건.
    전제: 중대산업재해 비해당(`isIndustrial = false`) ∧ 설계·제조·설치·관리상 결함 원인(`hasDefectCausalLink = true`) ∧ 사망 1명↑ ∨ 동일사고 2개월↑ 부상 10명↑ ∨ 동일원인 3개월↑ 질병 10명↑. -/
def isSeriousCivicAccident (isIndustrial : Bool) (hasDefectCausalLink : Bool)
    (deaths : Nat) (sameAccidentInjured2mPlus : Nat) (sameCauseDisease3mPlus : Nat) : Bool :=
  !isIndustrial && hasDefectCausalLink &&
  (decide (1 ≤ deaths) || decide (10 ≤ sameAccidentInjured2mPlus) || decide (10 ≤ sameCauseDisease3mPlus))

/-- 법 제2조제4호다목 + 단서: 다중이용업소 공중이용시설 바닥면적 문턱(제외시설 비해당 ∧ 1,000㎡ 이상). -/
def multiUseFloorMinSqm : Nat := 1000

def isPublicMultiUseVenue (isExcludedByProviso : Bool) (floorAreaSqm : Nat) : Bool :=
  !isExcludedByProviso && decide (multiUseFloorMinSqm ≤ floorAreaSqm)

/-- 영 제3조제4호가·마목 + 제4호 본문(제2호 시설물 제외) + 법 제2조제4호 단서:
    공중이용시설 도로교량(도로법 제10조 도로 ∧ 제2호 시설물·법 단서 제외 비해당 ∧ 연장 20m↑ ∧ 준공일 기준 10년 초과),
    주유소·LPG충전소(제2호 시설물·법 단서 제외 비해당 ∧ 2,000㎡↑). -/
def isPublicBridge (isRoadActArt10Bridge : Bool) (isExcludedByProvisoOrItem2 : Bool)
    (lengthMeters : Nat) (over10YearsSinceCompletion : Bool) : Bool :=
  isRoadActArt10Bridge && !isExcludedByProvisoOrItem2 &&
  decide (20 ≤ lengthMeters) && over10YearsSinceCompletion

def isPublicFuelStation (isExcludedByProvisoOrItem2 : Bool) (areaSqm : Nat) : Bool :=
  !isExcludedByProvisoOrItem2 && decide (2000 ≤ areaSqm)

/-- 법 제6조·제10조: 중대재해 처벌 유형(사망 vs 부상·질병). -/
inductive HarmKind where
  | death
  | injuryOrDisease
  deriving DecidableEq, Repr

/-- 법 제6조제1·2항 및 제10조제1·2항: 경영책임자등 징역 기준(월), 벌금 상한(만원), 병과 가능 여부.
    사망(제1항): 징역 하한 12개월(1년 이상) / 벌금 상한 100,000만원(10억원 이하) / 징역·벌금 병과 가능(`true`).
    부상·질병(제2항): 징역 상한 84개월(7년 이하) / 벌금 상한 10,000만원(1억원 이하) / 선택형(`false`). -/
def individualFineCapManwon : HarmKind → Nat
  | .death => 100000
  | .injuryOrDisease => 10000

def penaltyMayCumulate : HarmKind → Bool
  | .death => true
  | .injuryOrDisease => false

def individualFineCapIfBreachCaused (dutyBreachCausedAccident : Bool) (h : HarmKind) : Nat :=
  if dutyBreachCausedAccident then individualFineCapManwon h else 0

def deathMinPrisonMonths : Nat := 12
def injuryMaxPrisonMonths : Nat := 84

/-- 법 제6조제3항: 중대산업재해 형 확정 후 5년 이내 재범 가중(2분의 1까지 가중, 만원/월). -/
def art6FineCapWithRecidivism (dutyBreachCausedAccident : Bool) (h : HarmKind)
    (priorArt6Final : Bool) (within5Y : Bool) : Nat :=
  if !dutyBreachCausedAccident then 0
  else
    let base := individualFineCapManwon h
    if priorArt6Final && within5Y then base + base / 2 else base

def art6InjuryMaxPrisonWithRecidivism (dutyBreachCausedAccident : Bool)
    (priorArt6Final : Bool) (within5Y : Bool) : Nat :=
  if !dutyBreachCausedAccident then 0
  else if priorArt6Final && within5Y then injuryMaxPrisonMonths + injuryMaxPrisonMonths / 2
  else injuryMaxPrisonMonths

/-- 법 제7조·제11조: 법인·기관 양벌규정 벌금 상한(만원; 단서 법인·기관의 상당한 주의·감독 시 면책=0). -/
def corporateFineCapManwon (h : HarmKind) (hasDueDiligence : Bool) : Nat :=
  if hasDueDiligence then 0
  else match h with
    | .death => 500000
    | .injuryOrDisease => 100000

/-- 법 제8조제2항: 안전보건교육 정당한 사유 없는 미이행 과태료 상한(만원): 5,000만원 이하. -/
def eduNonComplianceFineCapManwon : Nat := 5000

/-- 영 제6조: 안전보건교육 시간 상한(20시간) 및 통보·연기 기한(일). -/
def sapaEduMaxHours : Nat := 20
def sapaEduNoticeDaysBefore : Nat := 30
def sapaEduDeferDaysBefore : Nat := 7
def sapaEduDeferReplyDays : Nat := 3

/-- 법 제15조제1항: 고의·중과실 의무위반 인과 시 징벌적 손해배상 상한(손해액 5배 이내).
    단서: 상당한 주의·감독 면책(`hasDueDiligence`)은 **법인 또는 기관**(`isEntity = true`)에 한정 적용. -/
def maxPunitiveDamages (actualDamage : Nat) (dutyBreachCausedAccident : Bool)
    (hasIntentOrGrossNegligence : Bool) (isEntity : Bool) (hasDueDiligence : Bool) : Nat :=
  if !dutyBreachCausedAccident || !hasIntentOrGrossNegligence then 0
  else if isEntity && hasDueDiligence then 0
  else 5 * actualDamage

/-- 영 제4조제2호: 안전·보건 전담조직 설치 의무(산안법 인력 ≥3명 ∧ (상시근로자 ≥500명 ∨ 토목건축 시공능력 ≤200위)). -/
def requiresDedicatedSafetyOrg (oshStaffCount : Nat) (workers : Nat)
    (isTop200CivilArchBuilder : Bool) : Bool :=
  decide (3 ≤ oshStaffCount) && (decide (500 ≤ workers) || isTop200CivilArchBuilder)

/-- 영 제4조제2호 후단: 시공능력평가액 순위 상위 200위에 새로 해당한 건설사업자의 전담조직 설치 기한(공시 다음 연도 1월 1일). -/
def newlyEnteredTop200InstallDeadline (announcedYear : Nat) : Nat × Nat × Nat :=
  (announcedYear + 1, 1, 1)

/-- 영 제4조·제5조·제8조·제10조: 반기 1회 이상 점검 충족(상·하반기 각 ≥1회) 및 연 1회 계획·점검 기준. -/
def satisfiesSemiAnnualCheck (h1Checks : Nat) (h2Checks : Nat) : Bool :=
  decide (1 ≤ h1Checks) && decide (1 ≤ h2Checks)

def semiAnnualChecksPerYear : Nat := 2
def annualCivicPlanPerYear : Nat := 1

/-- 영 제13조: 조치 이행사항 서면 보관 기간(년, 소상공인 제외 전제). -/
def recordRetentionYears (isSmallBusiness : Bool) : Nat :=
  if isSmallBusiness then 0 else 5

theorem ch2_worker_tiles : Cond.tiles ch2WorkerConds = true := by
  decide

theorem ch2_worker_exactly_one (w : Nat) :
    (ch2WorkerConds.filter (fun c => Cond.holds c w)).length = 1 :=
  Cond.tiles_exactly_one ch2WorkerConds ch2_worker_tiles w

theorem ch2_under5_excluded (w : Nat) (hw : w < 5) :
    ch2Applies w = false := by
  simp only [ch2Applies, decide_eq_false_iff_not]
  omega

theorem ch2_monotone {w1 w2 : Nat} (hle : w1 ≤ w2) (h : ch2Applies w1 = true) :
    ch2Applies w2 = true := by
  simp only [ch2Applies, decide_eq_true_eq] at h ⊢
  omega

theorem civic_excludes_industrial_and_requires_defect (d i s : Nat) :
    isSeriousCivicAccident true true d i s = false ∧
    isSeriousCivicAccident false false d i s = false := by
  simp [isSeriousCivicAccident]

theorem single_death_triggers_industrial (i s : Nat) :
    isSeriousIndustrialAccident true 1 i s = true ∧
    isSeriousIndustrialAccident false 1 i s = false := by
  simp [isSeriousIndustrialAccident]

theorem zero_casualties_not_industrial :
    isSeriousIndustrialAccident true 0 1 2 = false := by
  decide

theorem civic_requires_10_injured_when_no_death :
    isSeriousCivicAccident false true 0 9 9 = false ∧
    isSeriousCivicAccident false true 0 10 0 = true ∧
    isSeriousCivicAccident false true 0 0 10 = true := by
  decide

theorem public_facility_proviso_excludes (len area : Nat) (road ok10 : Bool) :
    isPublicMultiUseVenue true area = false ∧
    isPublicBridge road true len ok10 = false ∧
    isPublicBridge false false len ok10 = false ∧
    isPublicFuelStation true area = false := by
  simp [isPublicMultiUseVenue, isPublicBridge, isPublicFuelStation]

theorem corporate_cap_strictly_exceeds_individual (h : HarmKind) :
    individualFineCapManwon h < corporateFineCapManwon h false := by
  cases h <;> decide

theorem corporate_death_cap_is_5x_individual :
    corporateFineCapManwon .death false = 5 * individualFineCapManwon .death ∧
    corporateFineCapManwon .injuryOrDisease false = 10 * individualFineCapManwon .injuryOrDisease ∧
    penaltyMayCumulate .death = true ∧
    penaltyMayCumulate .injuryOrDisease = false := by
  decide

theorem due_diligence_exempts_corporate_fine (h : HarmKind) :
    corporateFineCapManwon h true = 0 := by
  simp [corporateFineCapManwon]

theorem art6_recidivism_adds_half :
    art6FineCapWithRecidivism true .death true true = 150000 ∧
    art6FineCapWithRecidivism true .death false true = 100000 ∧
    art6FineCapWithRecidivism true .injuryOrDisease true true = 15000 ∧
    art6InjuryMaxPrisonWithRecidivism true true true = 126 ∧
    art6InjuryMaxPrisonWithRecidivism true true false = 84 ∧
    art6FineCapWithRecidivism false .death true true = 0 := by
  decide

theorem punitive_damages_bounded_5x (dmg : Nat) (bc ig ent dd : Bool) :
    maxPunitiveDamages dmg bc ig ent dd ≤ 5 * dmg := by
  unfold maxPunitiveDamages
  cases bc <;> cases ig <;> cases ent <;> cases dd <;> simp

theorem punitive_damages_entity_proviso_distinction (dmg : Nat) :
    maxPunitiveDamages dmg false true false false = 0 ∧
    maxPunitiveDamages dmg true false false false = 0 ∧
    maxPunitiveDamages dmg true true true true = 0 ∧
    maxPunitiveDamages dmg true true false true = 5 * dmg := by
  simp [maxPunitiveDamages]

theorem dedicated_org_requires_3_osh_staff (staff w : Nat) (top200 : Bool) (h : staff < 3) :
    requiresDedicatedSafetyOrg staff w top200 = false := by
  simp only [requiresDedicatedSafetyOrg]
  have hnot : ¬(3 ≤ staff) := by omega
  simp [hnot]

theorem dedicated_org_500_or_top200_witness :
    requiresDedicatedSafetyOrg 3 500 false = true ∧
    requiresDedicatedSafetyOrg 3 100 true = true ∧
    requiresDedicatedSafetyOrg 3 499 false = false ∧
    requiresDedicatedSafetyOrg 2 600 true = false ∧
    newlyEnteredTop200InstallDeadline 2025 = (2026, 1, 1) := by
  decide

theorem edu_deadlines_strictly_ordered :
    sapaEduDeferReplyDays < sapaEduDeferDaysBefore ∧
    sapaEduDeferDaysBefore < sapaEduNoticeDaysBefore := by
  decide

theorem retention_5_years_for_non_small_business :
    recordRetentionYears false = 5 ∧ recordRetentionYears true = 0 := by
  decide

/-- 영 별표 4 제1호 가·나목: 최근 1년간(과태료 부과처분일~이후 동일 위반행위 적발일) 최고 부과차수의 다음 차수(최대 3차). -/
def sapaHighestPriorTier (priorTiersWithin1Y : List Nat) : Nat :=
  priorTiersWithin1Y.foldl max 0

def sapaEffectiveFineTier (priorTiersWithin1Y : List Nat) : Nat :=
  min 3 (sapaHighestPriorTier priorTiersWithin1Y + 1)

/-- 영 별표 4 제3호 개별기준(법 제8조제2항 안전보건교육 미이행 과태료, 원): 1차 1천만원, 2차 3천만원, 3차 이상 5천만원. -/
def sapaBp4BaseFineWon (tier : Nat) : Nat :=
  if tier ≤ 1 then 10000000
  else if tier = 2 then 30000000
  else 50000000

/-- 영 별표 4 제2호 + 제1호 다목:
    1) 제2호 규모별 감경: 상시근로자 50명 미만 ∨ 건설공사 50억원 미만 → 제3호의 2분의 1 범위 감경(`scaleCutPct ≤ 50`).
    2) 제1호 다목 재량 감경: 제2호 적용 후 금액의 2분의 1 범위 감경(`discCutPct ≤ 50`, 법정 4사유 중 1개 이상 인정 ∧ 체납 없음 전제). -/
def sapaBp4ReducedFineWon (tier : Nat) (isUnder50WorkersOr5BConst : Bool)
    (scaleCutPct : Nat) (hasDiscretionaryReason : Bool) (discCutPct : Nat)
    (hasArrears : Bool) : Nat :=
  let base := sapaBp4BaseFineWon tier
  let effScalePct := if isUnder50WorkersOr5BConst then min scaleCutPct 50 else 0
  let afterScale := base - (base * effScalePct) / 100
  let effDiscPct := if hasDiscretionaryReason && !hasArrears then min discCutPct 50 else 0
  afterScale - (afterScale * effDiscPct) / 100

theorem sapa_bp4_tiers_strictly_increasing_and_le_act_cap :
    sapaBp4BaseFineWon 1 < sapaBp4BaseFineWon 2 ∧
    sapaBp4BaseFineWon 2 < sapaBp4BaseFineWon 3 ∧
    sapaBp4BaseFineWon 3 = eduNonComplianceFineCapManwon * 10000 := by
  decide

theorem sapa_bp4_highest_tier_not_count :
    sapaEffectiveFineTier [] = 1 ∧
    sapaEffectiveFineTier [1] = 2 ∧
    sapaEffectiveFineTier [2] = 3 ∧
    sapaEffectiveFineTier [1, 2] = 3 := by
  decide

theorem sapa_bp4_reduced_le_base (tier sc dc : Nat) (small hr arr : Bool) :
    sapaBp4ReducedFineWon tier small sc hr dc arr ≤ sapaBp4BaseFineWon tier := by
  unfold sapaBp4ReducedFineWon
  dsimp only
  omega

theorem sapa_bp4_sequential_half_floor_witness :
    sapaBp4ReducedFineWon 1 true 50 true 50 false = 2500000 ∧
    sapaBp4ReducedFineWon 3 true 50 true 50 false = 12500000 ∧
    sapaBp4ReducedFineWon 3 false 50 true 50 true = 50000000 ∧
    sapaBp4ReducedFineWon 3 false 50 false 50 false = 50000000 := by
  decide

theorem semi_annual_requires_each_half_not_total_2 :
    satisfiesSemiAnnualCheck 2 0 = false ∧
    satisfiesSemiAnnualCheck 0 2 = false ∧
    satisfiesSemiAnnualCheck 1 1 = true ∧
    annualCivicPlanPerYear < semiAnnualChecksPerYear := by
  decide

end EnvFood.Sapa.Rules
