import Osh.Core.Threshold

/-!
# 산업안전보건법·시행령 — 안전보건관리체제 선임·전담·공동·총괄 문턱 및 법정 전제조건

- `@source` `KR:act:001766:20261208#15-1`, `#17-3`, `#18-3`, `#19-1`, `#62-1`,
  `KR:decree:003786:20261208#16-2`, `#16-4`, `#16-6`, `#16-7`, `#20-2`, `#20-3`, `#24-1`, `#52-0`
- 원문 파일: `upstream/central_web/285379_20261208.html`, `upstream/central_web/292361_20261208.html`
- 법정 전제조건(AD-07 및 COS 교차 검수 ORG-01·ORG-02 반영):
  - `영 제16조제2항`(ORG-02): 제1항(별표 3)에 따른 안전관리자 선임 대상 사업(`isBp3Covered = true`) 중 일정 규모 이상일 때만 전담 의무 성립.
  - `영 제16조제4항`(ORG-01): 같은 사업주(`sameEmployer = true`) ∧ 둘 이상의 사업장(`2 ≤ workplaceCount`) ∧ (같은 시·군·구 ∨ 경계 기준 15,000m(15km) 이내) ∧ 합산 규모 기준 충족 시에만 공동 안전관리자 허용.
  - `법 제19조제1항 단서`: 안전관리자 또는 보건관리자가 있거나 이를 두어야 하는 경우에는 안전보건관리담당자 선임 의무 제외.
  - `법 제62조제1항`: 관계수급인 근로자가 도급인의 사업장에서 작업(`hasSubcontractorOnSite = true`)하는 경우에만 안전보건총괄책임자 지정 의무 성립.
-/

namespace Osh.Org.System

open Osh

/-- 영 제16조제2항: 안전관리자 전담 사업장 기준. -/
inductive SafetyDedicatedSector where
  /-- 일반(비건설) 사업장: 상시근로자 300명 이상 -/
  | nonConstruction
  /-- 건설업(토목공사업 제외): 공사금액 120억원 이상 -/
  | constructionGeneral
  /-- 건설업 중 토목공사업: 공사금액 150억원 이상 -/
  | constructionCivil
  deriving DecidableEq, Repr

/-- 영 제16조제2항 전담 문턱(비건설: 명, 건설: 억원). -/
def dedicatedSafetyThreshold : SafetyDedicatedSector → Nat
  | .nonConstruction => 300
  | .constructionGeneral => 120
  | .constructionCivil => 150

/-- 영 제16조제2항: 안전관리자 전담 의무(ORG-02: 제1항 별표 3 선임 대상 사업 `isBp3Covered` 전제 포함). -/
def requiresDedicatedSafetyOfficer (isBp3Covered : Bool) (sec : SafetyDedicatedSector)
    (scale : Nat) : Bool :=
  isBp3Covered && decide (dedicatedSafetyThreshold sec ≤ scale)

/-- 영 제16조제4항: 둘 이상 사업장 공동 안전관리자 허용 여부(ORG-01 반영, 거리는 미터 단위 15,000m = 15km).
    전제조건: 별표 3 선임 대상 사업 ∧ 같은 사업주 ∧ 사업장 수 ≥ 2 ∧ (같은 시·군·구[자치구] ∨ 경계 거리 ≤ 15000m) ∧ 합계 규모 ≤ 문턱. -/
def jointSafetyOfficerAllowed (isBp3Covered : Bool) (sameEmployer : Bool) (workplaceCount : Nat)
    (sec : SafetyDedicatedSector) (totalScale : Nat)
    (sameMunicipality : Bool) (distanceMeters : Nat) : Bool :=
  isBp3Covered &&
  sameEmployer &&
  decide (2 ≤ workplaceCount) &&
  (sameMunicipality || decide (distanceMeters ≤ 15000)) &&
  decide (totalScale ≤ dedicatedSafetyThreshold sec)

/-- 영 제20조제2항: 보건관리자 전담 문턱(제1항 별표 5 선임 대상 중 상시근로자 300명 이상). -/
def dedicatedHealthMinWorkers : Nat := 300

def requiresDedicatedHealthOfficer (isBp5Covered : Bool) (workers : Nat) : Bool :=
  isBp5Covered && decide (dedicatedHealthMinWorkers ≤ workers)

/-- 영 제24조제1항: 안전보건관리담당자 선임 대상 5개 업종. -/
inductive ManagerIndustry where
  /-- 제1호: 제조업 -/
  | manufacturing
  /-- 제2호: 임업 -/
  | forestry
  /-- 제3호: 하수, 폐수 및 분뇨 처리업 -/
  | sewageWaste
  /-- 제4호: 폐기물 수집, 운반, 처리 및 원료 재생업 -/
  | wasteCollection
  /-- 제5호: 환경 정화 및 복원업 -/
  | envRemediation
  /-- 제1호~제5호 외 사업 -/
  | other
  deriving DecidableEq, Repr

def isManagerTargetIndustry : ManagerIndustry → Bool
  | .other => false
  | _ => true

/-- 법 제19조제1항 본문·단서 및 영 제24조제1항: 안전보건관리담당자 선임 의무(1명 이상).
    전제조건: 5개 업종 ∧ 20명 이상 50명 미만 ∧ ¬(안전관리자·보건관리자 존재 또는 선임의무). -/
def requiresSafetyHealthManager (ind : ManagerIndustry) (workers : Nat)
    (hasOrRequiresSafetyOrHealthOfficer : Bool) : Bool :=
  isManagerTargetIndustry ind &&
  decide (20 ≤ workers) &&
  decide (workers < 50) &&
  !hasOrRequiresSafetyOrHealthOfficer

/-- 영 제24조제1항 근로자 수 구간 분할표: [0, 20), [20, 50), [50, ∞). -/
def managerBandConds : List Cond :=
  [ [(.lt, 20)]
  , [(.ge, 20), (.lt, 50)]
  , [(.ge, 50)]
  ]

/-- 영 제52조: 안전보건총괄책임자 지정 대상 업종 분류. -/
inductive SupervisorSector where
  /-- 선박 및 보트 건조업: 관계수급인 포함 50명 이상 -/
  | shipbuilding
  /-- 1차 금속 제조업: 관계수급인 포함 50명 이상 -/
  | primaryMetal
  /-- 토사석 광업: 관계수급인 포함 50명 이상 -/
  | quarry
  /-- 그 밖의 일반 사업: 관계수급인 포함 100명 이상 -/
  | otherNonConstruction
  /-- 건설업: 관계수급인 공사금액 포함 총공사금액 20억원 이상 -/
  | construction
  deriving DecidableEq, Repr

def supervisorThreshold : SupervisorSector → Nat
  | .shipbuilding => 50
  | .primaryMetal => 50
  | .quarry => 50
  | .otherNonConstruction => 100
  | .construction => 20

/-- 법 제62조제1항 및 영 제52조: 안전보건총괄책임자 지정 의무.
    전제조건(AD-07): 관계수급인 근로자가 도급인의 사업장에서 작업(`hasSubcontractorOnSite = true`). -/
def requiresGeneralSupervisor (sec : SupervisorSector) (totalScale : Nat)
    (hasSubcontractorOnSite : Bool) : Bool :=
  hasSubcontractorOnSite && decide (supervisorThreshold sec ≤ totalScale)

/-- 영 제16조제6항·제7항, 영 제20조제3항: 선임·위탁·증원·교체·해임·해지 보고 기한(각 사유 발생일부터 14일 이내). -/
def officerReportDeadlineDays : Nat := 14

theorem manager_band_tiles : Cond.tiles managerBandConds = true := by
  decide

theorem manager_band_exactly_one (w : Nat) :
    (managerBandConds.filter (fun c => Cond.holds c w)).length = 1 :=
  Cond.tiles_exactly_one managerBandConds manager_band_tiles w

theorem manager_proviso_excludes (ind : ManagerIndustry) (w : Nat) :
    requiresSafetyHealthManager ind w true = false := by
  simp [requiresSafetyHealthManager]

theorem manager_50_or_more_false (ind : ManagerIndustry) (w : Nat) (h : 50 ≤ w) (p : Bool) :
    requiresSafetyHealthManager ind w p = false := by
  simp only [requiresSafetyHealthManager]
  have hlt : ¬(w < 50) := by omega
  simp [hlt]

theorem manager_under_20_false (ind : ManagerIndustry) (w : Nat) (h : w < 20) (p : Bool) :
    requiresSafetyHealthManager ind w p = false := by
  simp only [requiresSafetyHealthManager]
  have hge : ¬(20 ≤ w) := by omega
  simp [hge]

theorem supervisor_requires_subcontractor (sec : SupervisorSector) (scale : Nat) :
    requiresGeneralSupervisor sec scale false = false := by
  simp [requiresGeneralSupervisor]

theorem supervisor_monotone (sec : SupervisorSector) {s1 s2 : Nat} (hle : s1 ≤ s2)
    (h : requiresGeneralSupervisor sec s1 true = true) :
    requiresGeneralSupervisor sec s2 true = true := by
  simp only [requiresGeneralSupervisor, Bool.true_and, decide_eq_true_eq] at h ⊢
  omega

/-- ORG-02 검증: 별표 3 선임 대상 사업이 아니면 규모와 무관하게 안전관리자 전담 의무 미성립. -/
theorem dedicated_safety_requires_bp3_coverage (sec : SafetyDedicatedSector) (scale : Nat) :
    requiresDedicatedSafetyOfficer false sec scale = false := by
  simp [requiresDedicatedSafetyOfficer]

/-- ORG-01 검증: 별표 3 비대상·상이한 사업주·사업장 수 2개 미만이면 공동 안전관리자 선임 불가. -/
theorem joint_requires_same_employer_and_two_sites (sec : SafetyDedicatedSector)
    (totalScale dist : Nat) (sameMuni : Bool) :
    jointSafetyOfficerAllowed false true 2 sec totalScale sameMuni dist = false ∧
    jointSafetyOfficerAllowed true false 2 sec totalScale sameMuni dist = false ∧
    jointSafetyOfficerAllowed true true 1 sec totalScale sameMuni dist = false := by
  simp [jointSafetyOfficerAllowed]

theorem joint_requires_spatial_proximity (sec : SafetyDedicatedSector) (cnt totalScale dist : Nat)
    (hfar : 15000 < dist) :
    jointSafetyOfficerAllowed true true cnt sec totalScale false dist = false := by
  simp only [jointSafetyOfficerAllowed, Bool.true_and, Bool.false_or]
  have hle : ¬(dist ≤ 15000) := by omega
  simp [hle]

theorem joint_strictly_above_threshold_false (sec : SafetyDedicatedSector)
    (cnt totalScale dist : Nat) (cov sameEmp sameMuni : Bool)
    (hover : dedicatedSafetyThreshold sec < totalScale) :
    jointSafetyOfficerAllowed cov sameEmp cnt sec totalScale sameMuni dist = false ∧
    requiresDedicatedSafetyOfficer true sec totalScale = true := by
  simp only [jointSafetyOfficerAllowed, requiresDedicatedSafetyOfficer, Bool.true_and]
  have hnotle : ¬(totalScale ≤ dedicatedSafetyThreshold sec) := by omega
  have hge : dedicatedSafetyThreshold sec ≤ totalScale := by omega
  simp [hnotle, hge]

theorem dedicated_civil_ge_general :
    dedicatedSafetyThreshold .constructionGeneral < dedicatedSafetyThreshold .constructionCivil := by
  decide

theorem dedicated_nonConst_matches_health :
    dedicatedSafetyThreshold .nonConstruction = dedicatedHealthMinWorkers := rfl

theorem report_deadline_14_days : officerReportDeadlineDays = 14 := rfl

end Osh.Org.System
