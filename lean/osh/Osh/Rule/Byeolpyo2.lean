import Osh.Core.Threshold

/-!
# 산업안전보건법 시행규칙 별표 2 — 안전보건관리규정 작성 대상 사업 및 상시근로자 수

- `@source` `KR:rule:007364:20261208#25-1`, `KR:rule:007364:20261208#25-2`, `KR:rule:007364:20261208#byeolpyo-2`
- 원문 파일: `upstream/central_web/292611_20261208.html` (제25조),
  `upstream/attached/292611_20261208/2.json` (`<개정 2024. 6. 28.>`, 21/21줄 전문)
- 원문 인용:
  - 제25조제1항: "법 제25조제3항에 따라 안전보건관리규정을 작성해야 할 사업의 종류 및 상시근로자 수는 별표 2와 같다."
  - 제25조제2항: "제1항에 따른 사업의 사업주는 안전보건관리규정을 작성해야 할 사유가 발생한 날부터 30일 이내에 별표 3의 내용을 포함한 안전보건관리규정을 작성해야 한다."
  - 별표 2 제1호~제10호(제4호의2 포함, 총 11개 업종): "300명 이상"
  - 별표 2 제11호: "제1호부터 제4호까지, 제4호의2 및 제5호부터 제10호까지의 사업을 제외한 사업: 100명 이상"
-/

namespace Osh.Rule.Byeolpyo2

open Osh

/-- 시행규칙 별표 2 사업의 종류(11개 300명 업종 + 제11호 그 밖의 사업). -/
inductive RegIndustry where
  /-- 제1호: 농업 -/
  | agriculture
  /-- 제2호: 어업 -/
  | fishing
  /-- 제3호: 소프트웨어 개발 및 공급업 -/
  | swDev
  /-- 제4호: 컴퓨터 프로그래밍, 시스템 통합 및 관리업 -/
  | computerSys
  /-- 제4호의2: 영상ㆍ오디오물 제공 서비스업 -/
  | videoAudioService
  /-- 제5호: 정보서비스업 -/
  | infoService
  /-- 제6호: 금융 및 보험업 -/
  | financeInsurance
  /-- 제7호: 임대업; 부동산 제외 -/
  | rentalExclRealEstate
  /-- 제8호: 전문, 과학 및 기술 서비스업(연구개발업은 제외한다) -/
  | profSciTechExclRnD
  /-- 제9호: 사업지원 서비스업 -/
  | businessSupport
  /-- 제10호: 사회복지 서비스업 -/
  | socialWelfare
  /-- 제11호: 제1호~제10호(제4호의2 포함)를 제외한 사업 -/
  | other
  deriving DecidableEq, Repr

/-- 별표 2 제1호~제10호(제4호의2 포함) 300명 문턱 업종 전체 목록. -/
def lowHazardIndustries : List RegIndustry :=
  [ .agriculture
  , .fishing
  , .swDev
  , .computerSys
  , .videoAudioService
  , .infoService
  , .financeInsurance
  , .rentalExclRealEstate
  , .profSciTechExclRnD
  , .businessSupport
  , .socialWelfare
  ]

/-- 시행규칙 별표 2 업종별 상시근로자 수 문턱(명). -/
def regMinWorkers : RegIndustry → Nat
  | .other => 100
  | _ => 300

/-- 시행규칙 제25조제1항·별표 2: 안전보건관리규정 작성 의무 여부. -/
def requiresSafetyHealthReg (ind : RegIndustry) (workers : Nat) : Bool :=
  decide (regMinWorkers ind ≤ workers)

/-- 시행규칙 제25조제2항: 작성·변경 사유 발생일부터 30일 이내. -/
def regDraftDeadlineDays : Nat := 30

/-- 300명 문턱 구간표: [0, 300) 미대상, [300, ∞) 대상. -/
def tier300Conds : List Cond :=
  [[(.lt, 300)], [(.ge, 300)]]

/-- 100명 문턱 구간표: [0, 100) 미대상, [100, ∞) 대상. -/
def tier100Conds : List Cond :=
  [[(.lt, 100)], [(.ge, 100)]]

theorem bp2_lowHazard_count : lowHazardIndustries.length = 11 := by
  decide

theorem bp2_lowHazard_all_300 :
    lowHazardIndustries.all (fun i => decide (regMinWorkers i = 300)) = true := by
  decide

theorem bp2_other_is_100 : regMinWorkers .other = 100 := rfl

theorem bp2_tier300_tiles : Cond.tiles tier300Conds = true := by
  decide

theorem bp2_tier300_exactly_one (w : Nat) :
    (tier300Conds.filter (fun c => Cond.holds c w)).length = 1 :=
  Cond.tiles_exactly_one tier300Conds bp2_tier300_tiles w

theorem bp2_tier100_tiles : Cond.tiles tier100Conds = true := by
  decide

theorem bp2_tier100_exactly_one (w : Nat) :
    (tier100Conds.filter (fun c => Cond.holds c w)).length = 1 :=
  Cond.tiles_exactly_one tier100Conds bp2_tier100_tiles w

theorem bp2_minWorkers_binary (ind : RegIndustry) :
    regMinWorkers ind = 100 ∨ regMinWorkers ind = 300 := by
  cases ind <;> simp [regMinWorkers]

theorem bp2_monotone (ind : RegIndustry) {w1 w2 : Nat} (hle : w1 ≤ w2)
    (h : requiresSafetyHealthReg ind w1 = true) :
    requiresSafetyHealthReg ind w2 = true := by
  simp only [requiresSafetyHealthReg, decide_eq_true_eq] at h ⊢
  omega

theorem bp2_300_always_required (ind : RegIndustry) (w : Nat) (hw : 300 ≤ w) :
    requiresSafetyHealthReg ind w = true := by
  have hbin := bp2_minWorkers_binary ind
  simp only [requiresSafetyHealthReg, decide_eq_true_eq]
  rcases hbin with h100 | h300 <;> omega

theorem bp2_under100_never_required (ind : RegIndustry) (w : Nat) (hw : w < 100) :
    requiresSafetyHealthReg ind w = false := by
  have hbin := bp2_minWorkers_binary ind
  simp only [requiresSafetyHealthReg, decide_eq_false_iff_not]
  rcases hbin with h100 | h300 <;> omega

theorem bp2_deadline_positive : 0 < regDraftDeadlineDays := by
  decide

end Osh.Rule.Byeolpyo2
