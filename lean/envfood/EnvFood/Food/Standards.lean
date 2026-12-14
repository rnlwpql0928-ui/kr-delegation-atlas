import EnvFood.Core.Threshold

/-!
# 식품위생법 (`001805`) · 시행령 (`004097`) · 시행규칙 (`007634`) — 과징금·벌칙·가중·양벌·과태료 기준

- `@source` `KR:act:001805:20261008#82-1`, `#93-1`, `#93-2`, `#93-3`, `#93-4`,
  `#94-1`, `#94-2`, `#94-3`, `#95-0`, `#96-0`, `#97-0`, `#98-0`, `#100-0`,
  `#101-1`, `#101-2`, `#101-3`, `#101-4`,
  `KR:decree:004097:20260818#53-0`, `#byeolpyo-1`
- 원문 파일: `domains/envfood/sources/envfood_key_articles.txt` 및 `domains/envfood/sources/food_dec_288767_bp1.txt`
- 법정 전제조건(AD-07 및 COS 검수 반영):
  - `법 제82조제1항`: 제75조① 또는 제76조① 처분 해당(`hasSuspensionOrClosureGround = true`)이면서,
    제6조 위반(`isArt6Exclusion`) 및 총리령 중대사항(`isPrimeMinRuleExclusion`)에 모두 해당하지 않을 때만 10억원 이하 과징금 갈음 가능.
  - `법 제93조제1~4항`: 지정 질병 동물·금지성분을 **판매 목적**으로 제조·가공·수입·조리한 경우 하한형 적용;
    판매 시 `2~5배` 벌금 필수 병과; 제93조①·② 형 확정 후 5년 이내 재범 시 제3항 형의 `2배`까지 가중(`10배`).
  - `법 제94조제2·3항`: 제1항 죄로 **금고 이상의 형** 확정 후 5년 이내에 **다시 제1항의 죄를 범한 경우** `1년 이상 10년 이하` 징역 및 판매 시 `4~10배` 벌금 병과.
  - `영 별표 1`: 원 단위 실제 매출액을 백만원 단위 구간표에 매핑할 때 `salesWonToBracketMillionCeil`로 올림 변환해야 `20,000,001원 > 20백만원`이 2등급으로 정확히 배정됨.
-/

namespace EnvFood.Food.Standards

open EnvFood

/-- 법 제82조제1항: 영업정지 등 갈음 과징금 법정 상한(원: 10억원 이하).
    전제: 제75조①·제76조① 처분 대상(`hasSuspensionOrClosureGround = true`),
    제6조 위반(`isArt6Exclusion = false`) 및 총리령 중대사항(`isPrimeMinRuleExclusion = false`) 비해당. -/
def foodSurchargeMaxWon : Nat := 1000000000

def foodSurchargeAllowedCapWon (hasSuspensionOrClosureGround : Bool)
    (isArt6Exclusion : Bool) (isPrimeMinRuleExclusion : Bool) : Nat :=
  if hasSuspensionOrClosureGround && !isArt6Exclusion && !isPrimeMinRuleExclusion then
    foodSurchargeMaxWon
  else 0

/-- 법 제93조제1·2항: 최소 징역 하한(월) — 판매 목적 지정 질병 동물 36개월(3년↑), 금지성분 12개월(1년↑). -/
inductive Art93Offense where
  | diseasedAnimal
  | bannedIngredient
  deriving DecidableEq, Repr

def art93MinPrisonMonths : Art93Offense → Nat
  | .diseasedAnimal => 36
  | .bannedIngredient => 12

/-- 법 제93조제3·4항: 판매액 비례 필수 병과 벌금 하한·상한(원; 미판매 시 0, 제93조①·② 형 확정 후 5년 내 재범 시 상한 2배). -/
def art93FineMinWon (sold : Bool) (salesWon : Nat) : Nat :=
  if sold then 2 * salesWon else 0

def art93FineMaxWon (sold : Bool) (salesWon : Nat) (art93RecidivismWithin5Y : Bool) : Nat :=
  if !sold then 0
  else if art93RecidivismWithin5Y then 2 * (5 * salesWon)
  else 5 * salesWon

/-- 법 제94조제2·3항: 제1항 죄 금고 이상 형 확정 후 5년 내 재범 시 징역 범위(12~120개월) 및 판매액 비례 벌금(4~10배). -/
def art94RecidivismMinPrisonMonths (priorImprisonmentFinal5Y : Bool) (reoffendedArt94_1 : Bool) : Nat :=
  if priorImprisonmentFinal5Y && reoffendedArt94_1 then 12 else 0

def art94RecidivismMaxPrisonMonths : Nat := 120

def art94RecidivismFineMinWon (priorImprisonmentFinal5Y : Bool) (reoffendedArt94_1 : Bool)
    (sold : Bool) (salesWon : Nat) : Nat :=
  if priorImprisonmentFinal5Y && reoffendedArt94_1 && sold then 4 * salesWon else 0

def art94RecidivismFineMaxWon (priorImprisonmentFinal5Y : Bool) (reoffendedArt94_1 : Bool)
    (sold : Bool) (salesWon : Nat) : Nat :=
  if priorImprisonmentFinal5Y && reoffendedArt94_1 && sold then 10 * salesWon else 0

/-- 형벌 병과 방식: 선택형(`optionalOr`), 임의적 병과 가능(`mayCumulate`), 판매 시 필수 병과(`mustCumulateOnSale`). -/
inductive PenaltyCumulation where
  | optionalOr
  | mayCumulate
  | mustCumulateOnSale
  deriving DecidableEq, Repr

/-- 법 제94조~제98조 일반 형사 벌칙 상한(징역: 월, 벌금: 만원, 병과 방식). -/
structure FoodCriminalTier where
  article : Nat
  maxPrisonMonths : Nat
  maxFineManwon : Nat
  cumulation : PenaltyCumulation
  deriving DecidableEq, Repr

/-- 제94조①(10년/1억, 병과가능), 제95조(5년/5천만, 병과가능), 제97조(3년/3천만, 선택), 제98조(1년/1천만, 선택).
    제96조는 제51조·제52조 위반에 대해 3년/3천만 병과가능이나, 2019헌바141(2023.3.23.) 단순위헌 결정이
    '제52조제2항을 위반한 자' 부분에 내려졌고 제97조와 동일 형량(36개월/3,000만원)이므로
    엄격 단조감소 목록인 `foodCriminalTiers`와 분리하여 `art96RemainingTier`에 별도 명시함. -/
def art96RemainingTier : FoodCriminalTier :=
  ⟨96, 36, 3000, .mayCumulate⟩

def foodCriminalTiers : List FoodCriminalTier :=
  [ ⟨94, 120, 10000, .mayCumulate⟩
  , ⟨95, 60, 5000, .mayCumulate⟩
  , ⟨97, 36, 3000, .optionalOr⟩
  , ⟨98, 12, 1000, .optionalOr⟩
  ]

/-- 법 제100조 양벌규정:
    제93조① 위반 시 법인·개인 1억5천만원 이하, 제93조② 위반 시 5천만원 이하;
    제93조③ 및 제94~97조 위반 시 해당 조문 벌금형 적용(단, 상당한 주의·감독 시 면책=0). -/
def art100CorporateFineCapManwon (offense : Art93Offense) (hasDueDiligence : Bool) : Nat :=
  if hasDueDiligence then 0
  else match offense with
    | .diseasedAnimal => 15000
    | .bannedIngredient => 5000

def art100DelegatedFineCapManwon (underlyingFineCapManwon : Nat) (hasDueDiligence : Bool) : Nat :=
  if hasDueDiligence then 0 else underlyingFineCapManwon

/-- 법 제101조제1항~제4항: 과태료 4단계 법정 상한(만원): 1000, 500, 300, 100. -/
def foodAdminFineCeilingsManwon : List Nat :=
  [1000, 500, 300, 100]

theorem food_criminal_prison_strictly_decreasing :
    strictlyDecreasing (foodCriminalTiers.map FoodCriminalTier.maxPrisonMonths) = true := by
  decide

theorem food_criminal_fine_strictly_decreasing :
    strictlyDecreasing (foodCriminalTiers.map FoodCriminalTier.maxFineManwon) = true := by
  decide

theorem food_admin_fine_ceilings_strictly_decreasing :
    strictlyDecreasing foodAdminFineCeilingsManwon = true := by
  decide

theorem food_surcharge_proviso_excludes :
    foodSurchargeAllowedCapWon false false false = 0 ∧
    foodSurchargeAllowedCapWon true true false = 0 ∧
    foodSurchargeAllowedCapWon true false true = 0 ∧
    foodSurchargeAllowedCapWon true false false = 1000000000 := by
  decide

theorem art93_diseased_gt_banned :
    art93MinPrisonMonths .bannedIngredient < art93MinPrisonMonths .diseasedAnimal := by
  decide

theorem art93_fine_min_le_max (sold : Bool) (sales : Nat) (recid : Bool) :
    art93FineMinWon sold sales ≤ art93FineMaxWon sold sales recid := by
  cases sold <;> cases recid <;> simp [art93FineMinWon, art93FineMaxWon] <;> omega

theorem art93_recidivism_doubles_cap (sales : Nat) :
    art93FineMaxWon true sales true = 2 * art93FineMaxWon true sales false := by
  simp [art93FineMaxWon]

theorem art94_recidivism_fine_min_le_max (prior reoff sold : Bool) (sales : Nat) :
    art94RecidivismFineMinWon prior reoff sold sales ≤
    art94RecidivismFineMaxWon prior reoff sold sales := by
  cases prior <;> cases reoff <;> cases sold <;>
    simp [art94RecidivismFineMinWon, art94RecidivismFineMaxWon] <;> omega

theorem art100_due_diligence_exempts (o : Art93Offense) :
    art100CorporateFineCapManwon o true = 0 ∧
    art100CorporateFineCapManwon .bannedIngredient false <
      art100CorporateFineCapManwon .diseasedAnimal false := by
  cases o <;> decide

/-- 영 별표 1: 영업정지 등 갈음 과징금 1일 산정표 항목(매출액: 백만원 올림 환산값, 1일 과징금: 만원). -/
structure SurchargeBracket where
  grade : Nat
  cond : Cond
  dailyManwon : Nat
  deriving DecidableEq, Repr

/-- 영 별표 1 제1호 나~라목: 매출금액 산정 경로. -/
inductive FoodSalesBasis where
  /-- 전년도 1년간 총매출액(나·다목 본문) -/
  | prevYearAnnual (annualWon : Nat)
  /-- 신규사업·휴업 시 분기·월·일별 환산 연매출액(나·다목 단서) -/
  | annualizedWon (convertedAnnualWon : Nat)
  /-- 품목 제조정지: 처분일 속한 달 직전 3개월 매출액 × 4(라목 본문) -/
  | itemLastQuarter (quarterSalesWon : Nat)
  /-- 품목 제조정지 단서: 전월(불가 시 당월) 1일 평균매출액 × 365(라목 단서) -/
  | itemDailyAvg (dailyAvgWon : Nat)
  deriving DecidableEq, Repr

/-- 영 별표 1 제2호 가~다목 및 제1호 나~라목 구분(영업정지·품목류·품목 제조정지). -/
inductive FoodBusinessKind where
  | nonMfg
  | mfg
  | itemClass
  | singleItem
  deriving DecidableEq, Repr

/-- 영 별표 1 제1호 나~라목 허용 매출 산정 경로 검증(품목 제조정지만 라목 3개월×4/일평균×365 허용). -/
def isValidFoodSalesBasis : FoodBusinessKind → FoodSalesBasis → Bool
  | .singleItem, .itemLastQuarter _ => true
  | .singleItem, .itemDailyAvg _ => true
  | .singleItem, _ => false
  | _, .prevYearAnnual _ => true
  | _, .annualizedWon _ => true
  | _, _ => false

/-- 영 별표 1 제1호 가·라·마목: 1개월=30일, 품목 직전 3개월×4, 1일 평균×365, 총액 10억원(100,000만원) 상한. -/
def foodSuspensionMonthDays : Nat := 30
def foodItemQuarterMult : Nat := 4
def foodDailyAnnualMult : Nat := 365
def foodSurchargeCapManwon : Nat := 100000

def annualizeFoodSalesWon : FoodSalesBasis → Nat
  | .prevYearAnnual w => w
  | .annualizedWon w => w
  | .itemLastQuarter q => q * foodItemQuarterMult
  | .itemDailyAvg d => d * foodDailyAnnualMult

/-- 원 단위 매출액을 백만원 단위 구간표 경계 비교용 정수(올림)로 변환.
    `won > m * 1_000_000 ↔ salesWonToBracketMillionCeil won > m` 를 정확히 보존함(예: 20,000,001원 → 21 → 2등급). -/
def salesWonToBracketMillionCeil (won : Nat) : Nat :=
  (won + 999999) / 1000000

theorem sales_won_gt_iff_ceil_gt (won m : Nat) :
    won > m * 1000000 ↔ salesWonToBracketMillionCeil won > m := by
  unfold salesWonToBracketMillionCeil
  omega

theorem sales_won_le_iff_ceil_le (won m : Nat) :
    won ≤ m * 1000000 ↔ salesWonToBracketMillionCeil won ≤ m := by
  unfold salesWonToBracketMillionCeil
  omega

theorem sales_won_boundary_20m_plus_1_won :
    salesWonToBracketMillionCeil 20000000 = 20 ∧
    salesWonToBracketMillionCeil 20000001 = 21 := by
  decide

def computeFoodSurchargeManwon (days : Nat) (dailyManwon : Nat) : Nat :=
  min (days * dailyManwon) foodSurchargeCapManwon

/-- 영 별표 1 제2호 가목: 식품 및 식품첨가물 제조업ㆍ가공업 외의 영업(26등급, 매출액 백만원). -/
def bp1NonMfgTable : List SurchargeBracket :=
  [ ⟨1, [(.le, 20)], 5⟩
  , ⟨2, [(.gt, 20), (.le, 30)], 8⟩
  , ⟨3, [(.gt, 30), (.le, 50)], 10⟩
  , ⟨4, [(.gt, 50), (.le, 100)], 13⟩
  , ⟨5, [(.gt, 100), (.le, 150)], 16⟩
  , ⟨6, [(.gt, 150), (.le, 210)], 23⟩
  , ⟨7, [(.gt, 210), (.le, 270)], 31⟩
  , ⟨8, [(.gt, 270), (.le, 330)], 39⟩
  , ⟨9, [(.gt, 330), (.le, 400)], 47⟩
  , ⟨10, [(.gt, 400), (.le, 470)], 56⟩
  , ⟨11, [(.gt, 470), (.le, 550)], 66⟩
  , ⟨12, [(.gt, 550), (.le, 650)], 78⟩
  , ⟨13, [(.gt, 650), (.le, 750)], 88⟩
  , ⟨14, [(.gt, 750), (.le, 850)], 94⟩
  , ⟨15, [(.gt, 850), (.le, 1000)], 100⟩
  , ⟨16, [(.gt, 1000), (.le, 1200)], 106⟩
  , ⟨17, [(.gt, 1200), (.le, 1500)], 112⟩
  , ⟨18, [(.gt, 1500), (.le, 2000)], 118⟩
  , ⟨19, [(.gt, 2000), (.le, 2500)], 124⟩
  , ⟨20, [(.gt, 2500), (.le, 3000)], 130⟩
  , ⟨21, [(.gt, 3000), (.le, 4000)], 136⟩
  , ⟨22, [(.gt, 4000), (.le, 5000)], 165⟩
  , ⟨23, [(.gt, 5000), (.le, 6500)], 211⟩
  , ⟨24, [(.gt, 6500), (.le, 8000)], 266⟩
  , ⟨25, [(.gt, 8000), (.le, 10000)], 330⟩
  , ⟨26, [(.gt, 10000)], 367⟩
  ]

/-- 영 별표 1 제2호 나목: 식품 및 식품첨가물 제조업ㆍ가공업의 영업(33등급, 매출액 백만원). -/
def bp1MfgTable : List SurchargeBracket :=
  [ ⟨1, [(.le, 100)], 12⟩
  , ⟨2, [(.gt, 100), (.le, 200)], 14⟩
  , ⟨3, [(.gt, 200), (.le, 310)], 17⟩
  , ⟨4, [(.gt, 310), (.le, 430)], 20⟩
  , ⟨5, [(.gt, 430), (.le, 560)], 27⟩
  , ⟨6, [(.gt, 560), (.le, 700)], 34⟩
  , ⟨7, [(.gt, 700), (.le, 860)], 42⟩
  , ⟨8, [(.gt, 860), (.le, 1040)], 51⟩
  , ⟨9, [(.gt, 1040), (.le, 1240)], 62⟩
  , ⟨10, [(.gt, 1240), (.le, 1460)], 73⟩
  , ⟨11, [(.gt, 1460), (.le, 1710)], 86⟩
  , ⟨12, [(.gt, 1710), (.le, 2000)], 94⟩
  , ⟨13, [(.gt, 2000), (.le, 2300)], 100⟩
  , ⟨14, [(.gt, 2300), (.le, 2600)], 106⟩
  , ⟨15, [(.gt, 2600), (.le, 3000)], 112⟩
  , ⟨16, [(.gt, 3000), (.le, 3400)], 118⟩
  , ⟨17, [(.gt, 3400), (.le, 3800)], 124⟩
  , ⟨18, [(.gt, 3800), (.le, 4300)], 140⟩
  , ⟨19, [(.gt, 4300), (.le, 4800)], 157⟩
  , ⟨20, [(.gt, 4800), (.le, 5400)], 176⟩
  , ⟨21, [(.gt, 5400), (.le, 6000)], 197⟩
  , ⟨22, [(.gt, 6000), (.le, 6700)], 219⟩
  , ⟨23, [(.gt, 6700), (.le, 7500)], 245⟩
  , ⟨24, [(.gt, 7500), (.le, 8600)], 278⟩
  , ⟨25, [(.gt, 8600), (.le, 10000)], 321⟩
  , ⟨26, [(.gt, 10000), (.le, 12000)], 380⟩
  , ⟨27, [(.gt, 12000), (.le, 15000)], 466⟩
  , ⟨28, [(.gt, 15000), (.le, 20000)], 604⟩
  , ⟨29, [(.gt, 20000), (.le, 25000)], 777⟩
  , ⟨30, [(.gt, 25000), (.le, 30000)], 949⟩
  , ⟨31, [(.gt, 30000), (.le, 35000)], 1122⟩
  , ⟨32, [(.gt, 35000), (.le, 40000)], 1295⟩
  , ⟨33, [(.gt, 40000)], 1381⟩
  ]

/-- 영 별표 1 제2호 다목: 품목 또는 품목류 제조(33등급, 매출액 백만원). -/
def bp1ItemTable : List SurchargeBracket :=
  [ ⟨1, [(.le, 100)], 12⟩
  , ⟨2, [(.gt, 100), (.le, 200)], 14⟩
  , ⟨3, [(.gt, 200), (.le, 300)], 16⟩
  , ⟨4, [(.gt, 300), (.le, 400)], 19⟩
  , ⟨5, [(.gt, 400), (.le, 500)], 24⟩
  , ⟨6, [(.gt, 500), (.le, 650)], 31⟩
  , ⟨7, [(.gt, 650), (.le, 800)], 39⟩
  , ⟨8, [(.gt, 800), (.le, 950)], 47⟩
  , ⟨9, [(.gt, 950), (.le, 1100)], 55⟩
  , ⟨10, [(.gt, 1100), (.le, 1300)], 65⟩
  , ⟨11, [(.gt, 1300), (.le, 1500)], 76⟩
  , ⟨12, [(.gt, 1500), (.le, 1700)], 86⟩
  , ⟨13, [(.gt, 1700), (.le, 2000)], 100⟩
  , ⟨14, [(.gt, 2000), (.le, 2300)], 106⟩
  , ⟨15, [(.gt, 2300), (.le, 2700)], 112⟩
  , ⟨16, [(.gt, 2700), (.le, 3100)], 118⟩
  , ⟨17, [(.gt, 3100), (.le, 3600)], 124⟩
  , ⟨18, [(.gt, 3600), (.le, 4100)], 142⟩
  , ⟨19, [(.gt, 4100), (.le, 4700)], 163⟩
  , ⟨20, [(.gt, 4700), (.le, 5300)], 185⟩
  , ⟨21, [(.gt, 5300), (.le, 6000)], 209⟩
  , ⟨22, [(.gt, 6000), (.le, 6700)], 235⟩
  , ⟨23, [(.gt, 6700), (.le, 7400)], 261⟩
  , ⟨24, [(.gt, 7400), (.le, 8200)], 289⟩
  , ⟨25, [(.gt, 8200), (.le, 9000)], 318⟩
  , ⟨26, [(.gt, 9000), (.le, 10000)], 351⟩
  , ⟨27, [(.gt, 10000), (.le, 11000)], 388⟩
  , ⟨28, [(.gt, 11000), (.le, 12000)], 425⟩
  , ⟨29, [(.gt, 12000), (.le, 13000)], 462⟩
  , ⟨30, [(.gt, 13000), (.le, 15000)], 518⟩
  , ⟨31, [(.gt, 15000), (.le, 17000)], 592⟩
  , ⟨32, [(.gt, 17000), (.le, 20000)], 684⟩
  , ⟨33, [(.gt, 20000)], 740⟩
  ]

def selectBp1Table : FoodBusinessKind → List SurchargeBracket
  | .nonMfg => bp1NonMfgTable
  | .mfg => bp1MfgTable
  | .itemClass | .singleItem => bp1ItemTable

def lookupBp1DailyManwon (kind : FoodBusinessKind) (basis : FoodSalesBasis) : Nat :=
  if !isValidFoodSalesBasis kind basis then 0
  else
    let revM := salesWonToBracketMillionCeil (annualizeFoodSalesWon basis)
    match (selectBp1Table kind).find? (fun b => Cond.holds b.cond revM) with
    | some b => b.dailyManwon
    | none => 0

theorem bp1_nonMfg_tiles : Cond.tiles (bp1NonMfgTable.map SurchargeBracket.cond) = true := by
  decide

theorem bp1_nonMfg_exactly_one (revM : Nat) :
    ((bp1NonMfgTable.map SurchargeBracket.cond).filter (fun c => Cond.holds c revM)).length = 1 :=
  Cond.tiles_exactly_one (bp1NonMfgTable.map SurchargeBracket.cond) bp1_nonMfg_tiles revM

theorem bp1_mfg_tiles : Cond.tiles (bp1MfgTable.map SurchargeBracket.cond) = true := by
  decide

theorem bp1_mfg_exactly_one (revM : Nat) :
    ((bp1MfgTable.map SurchargeBracket.cond).filter (fun c => Cond.holds c revM)).length = 1 :=
  Cond.tiles_exactly_one (bp1MfgTable.map SurchargeBracket.cond) bp1_mfg_tiles revM

theorem bp1_item_tiles : Cond.tiles (bp1ItemTable.map SurchargeBracket.cond) = true := by
  decide

theorem bp1_item_exactly_one (revM : Nat) :
    ((bp1ItemTable.map SurchargeBracket.cond).filter (fun c => Cond.holds c revM)).length = 1 :=
  Cond.tiles_exactly_one (bp1ItemTable.map SurchargeBracket.cond) bp1_item_tiles revM

theorem bp1_all_three_tables_strictly_increasing :
    strictlyIncreasing (bp1NonMfgTable.map SurchargeBracket.dailyManwon) = true ∧
    strictlyIncreasing (bp1MfgTable.map SurchargeBracket.dailyManwon) = true ∧
    strictlyIncreasing (bp1ItemTable.map SurchargeBracket.dailyManwon) = true := by
  decide

theorem bp1_row_counts :
    bp1NonMfgTable.length = 26 ∧ bp1MfgTable.length = 33 ∧ bp1ItemTable.length = 33 := by
  decide

theorem bp1_lookup_won_boundary_witness :
    lookupBp1DailyManwon .nonMfg (.prevYearAnnual 20000000) = 5 ∧
    lookupBp1DailyManwon .nonMfg (.prevYearAnnual 20000001) = 8 ∧
    lookupBp1DailyManwon .nonMfg (.itemLastQuarter 50000000) = 0 ∧
    lookupBp1DailyManwon .singleItem (.itemLastQuarter 50000000) = 14 := by
  decide

theorem bp1_computed_le_act_cap (days daily : Nat) :
    computeFoodSurchargeManwon days daily ≤ foodSurchargeCapManwon := by
  unfold computeFoodSurchargeManwon
  exact Nat.min_le_right _ _

theorem art94_recidivism_requires_prior_reoff_and_sale (sales : Nat) :
    art94RecidivismFineMaxWon false true true sales = 0 ∧
    art94RecidivismFineMaxWon true false true sales = 0 ∧
    art94RecidivismFineMaxWon true true false sales = 0 ∧
    art94RecidivismMinPrisonMonths true true = 12 ∧
    art94RecidivismMinPrisonMonths true false = 0 := by
  simp [art94RecidivismFineMaxWon, art94RecidivismMinPrisonMonths]

end EnvFood.Food.Standards
