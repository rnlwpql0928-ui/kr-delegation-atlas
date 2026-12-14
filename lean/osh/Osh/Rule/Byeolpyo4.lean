import Osh.Core.Threshold

/-!
# 산업안전보건법 시행규칙 별표 4 및 제26조·제27조 — 안전보건교육 교육과정별 교육시간

- `@source` `KR:rule:007364:20261208#byeolpyo-4`, `KR:rule:007364:20261208#26-1`,
  `KR:rule:007364:20261208#27-1`, `KR:rule:007364:20261208#27-5`
- 원문 파일: `upstream/attached/292611_20261208/4.json` (`<개정 2026. 12. 2.>`, 131/131줄 전문),
  `upstream/central_web/292611_20261208.html` (제26조, 제27조, 제28조, 제29조, 제95조, 제131조)
- 정밀도·전제조건 보완(COS 교차 검수 EDU-01~EDU-06 반영):
  1. 모든 최소 교육시간 및 50% 감경 산식은 **분(minute, 1시간 = 60분)** 단위로 정확히 표현하여
     `1시간(60분) × 1/2 = 30분`이 정수 나눗셈 절삭(0시간) 없이 정확히 보존된다(EDU-02).
  2. 채용 시 교육·작업내용 변경 시 교육은 원문 문언 그대로의 열거형(`ContractDuration`: 일용·1주일 이하 /
     1주일 초과 1개월 이하 / 그 밖의 근로자·무기계약 포함)을 1차 정본으로 두고,
     표준 30일 환산 일수 구간표(`hiringContractDayTable`)를 별도 모델로 분리한다(EDU-01).
  3. 규칙 제27조제5항은 제1호(채용 시 교육: 한국표준산업분류 세분류 동일 업종 6개월 이상 + 이직 후 1년 이내)와
     제2호(특별교육: 동일 특별교육 대상작업 6개월 이상 + 이직 후 1년 이내 또는 동일 사업장 타 작업 배치 후 1년 이내)를
     독립 전제조건으로 분리한다(EDU-03).
  4. 별표 4 비고 3 감경은 `Note3Course`(제1호 가~라목 및 제1호의2)에만 적용되며 건설업 기초교육(마목)은 제외한다(EDU-04).
  5. 규칙 제26조제1항 후단의 특별교육 → 채용·작업변경 교육 간주 관계를 `deemedFulfilledBySpecial`로 직접 형식화한다(EDU-06).
-/

namespace Osh.Rule.Byeolpyo4

open Osh

/-- 별표 4 제1호 가목: 근로자 정기교육 대상 구분(매반기 기준). -/
inductive WorkerRegularGroup where
  /-- 1) 사무직 종사 근로자: 매반기 6시간(360분) 이상 -/
  | office
  /-- 2)가) 판매업무에 직접 종사하는 근로자: 매반기 6시간(360분) 이상 -/
  | salesDirect
  /-- 2)나) 판매업무에 직접 종사하는 근로자 외의 근로자: 매반기 12시간(720분) 이상 -/
  | otherField
  deriving DecidableEq, Repr

/-- 별표 4 제1호 가목: 근로자 정기교육 매반기 최소 시간(시간 / 분). -/
def workerRegularHalfYearHours : WorkerRegularGroup → Nat
  | .office => 6
  | .salesDirect => 6
  | .otherField => 12

def workerRegularHalfYearMinutes (g : WorkerRegularGroup) : Nat :=
  workerRegularHalfYearHours g * 60

/-- 별표 4 제1호 나·다목 원문 계약기간 구분(EDU-01: 달력상 1개월 및 무기계약 포함 원문 정본). -/
inductive ContractDuration where
  /-- 일용근로자 및 근로계약기간이 1주일 이하인 기간제근로자 -/
  | dailyOrUpToOneWeek
  /-- 근로계약기간이 1주일 초과 1개월 이하인 기간제근로자 -/
  | overOneWeekUpToOneMonth
  /-- 그 밖의 근로자(1개월 초과 기간제 및 무기계약근로자 포함) -/
  | otherOrIndefinite
  deriving DecidableEq, Repr

/-- 별표 4 제1호 나목: 채용 시 교육 최소 시간(시간 / 분). -/
def hiringHours : ContractDuration → Nat
  | .dailyOrUpToOneWeek => 1
  | .overOneWeekUpToOneMonth => 4
  | .otherOrIndefinite => 8

def hiringMinutes (d : ContractDuration) : Nat :=
  hiringHours d * 60

/-- 별표 4 제1호 다목: 작업내용 변경 시 교육 최소 시간(시간 / 분). -/
def taskChangeHours : ContractDuration → Nat
  | .dailyOrUpToOneWeek => 1
  | .overOneWeekUpToOneMonth => 2
  | .otherOrIndefinite => 2

def taskChangeMinutes (d : ContractDuration) : Nat :=
  taskChangeHours d * 60

structure EduBracket where
  cond : Cond
  hours : Nat
  deriving DecidableEq, Repr

/-- 표준 30일 월 환산 일수 구간표(1주일=7일, 1개월=30일 근사 모델의 빈틈·겹침 부재 검증용). -/
def hiringContractDayTable : List EduBracket :=
  [ ⟨[(.ge, 1), (.le, 7)], 1⟩
  , ⟨[(.gt, 7), (.le, 30)], 4⟩
  , ⟨[(.gt, 30)], 8⟩
  ]

/-- 작업내용 변경 시 교육 일수 구간표(1주일=7일). -/
def taskChangeDayTable : List EduBracket :=
  [ ⟨[(.ge, 1), (.le, 7)], 1⟩
  , ⟨[(.gt, 7)], 2⟩
  ]

/-- 별표 4 제1호 라목: 근로자 특별교육 구분. -/
inductive SpecialEduKind where
  /-- 1) 일용·1주일 이하 기간제(별표 5 제1호라목 제39호 제외): 2시간(120분) 이상 -/
  | shortTermNon39
  /-- 2) 일용·1주일 이하 기간제(별표 5 제1호라목 제39호): 8시간(480분) 이상 -/
  | shortTermItem39
  /-- 3)가) 그 밖의 근로자(통상): 16시간(960분) 이상(최초 4시간 + 3개월 내 12시간 분할 가능) -/
  | regularFull
  /-- 3)나) 그 밖의 근로자(단기간 또는 간헐적 작업): 2시간(120분) 이상 -/
  | regularShortOrIntermittent
  deriving DecidableEq, Repr

def workerSpecialHours : SpecialEduKind → Nat
  | .shortTermNon39 => 2
  | .shortTermItem39 => 8
  | .regularFull => 16
  | .regularShortOrIntermittent => 2

def workerSpecialMinutes (k : SpecialEduKind) : Nat :=
  workerSpecialHours k * 60

/-- 별표 4 제1호 라목 3)가), 제1호의2 라목, 제3호 나목: 16시간 특별교육 분할 구조. -/
def specialSplitInitialHours : Nat := 4
def specialSplitRemainderHours : Nat := 12
def specialSplitWindowMonths : Nat := 3

/-- 별표 4 제1호 마목: 건설업 기초안전ㆍ보건교육(건설 일용근로자): 4시간(240분) 이상. -/
def constructionBasicHours : Nat := 4

/-- 별표 4 제1호 비고 2: 일용근로자 동일 사업장·동일 업무 재종사 면제(이수일 후 1주일=7일 이내, 나목·라목 한정). -/
def dailyWorkerRehireExempt (isDailyWorker : Bool) (sameWorkplace : Bool)
    (sameWork : Bool) (isHiringOrSpecial : Bool) (daysSinceCompletion : Nat) : Bool :=
  isDailyWorker && sameWorkplace && sameWork && isHiringOrSpecial &&
  decide (daysSinceCompletion ≤ 7)

/-- 시행규칙 제26조제1항 후단: 특별교육 실시 시 채용 시 교육 및 작업내용 변경 시 교육 실시 간주(EDU-06). -/
inductive WorkerCourse where
  | regular
  | hiring
  | taskChange
  | special
  | constructionBasic
  deriving DecidableEq, Repr

def deemedFulfilledBySpecial (completedSpecial : Bool) : WorkerCourse → Bool
  | .hiring => completedSpecial
  | .taskChange => completedSpecial
  | _ => false

/-- 별표 4 제1호의2: 관리감독자 안전보건교육(연간/회당 시간). -/
structure SupervisorHours where
  regularAnnual : Nat
  hiring : Nat
  taskChange : Nat
  specialFull : Nat
  specialIntermittent : Nat
  deriving DecidableEq, Repr

def supervisorEdu : SupervisorHours :=
  ⟨16, 8, 2, 16, 2⟩

/-- 별표 4 제2호: 안전보건관리책임자 등 직무교육(제29조제2항 관련). -/
inductive DutyRole where
  /-- 가. 안전보건관리책임자: 신규 6시간, 보수 6시간 -/
  | orgHead
  /-- 나. 안전관리자, 안전관리전문기관 종사자: 신규 34시간, 보수 24시간 -/
  | safetyOfficer
  /-- 다. 보건관리자, 보건관리전문기관 종사자: 신규 34시간, 보수 24시간 -/
  | healthOfficer
  /-- 라. 건설재해예방전문지도기관 종사자: 신규 34시간, 보수 24시간 -/
  | constructionGuidance
  /-- 마. 석면조사기관 종사자: 신규 34시간, 보수 24시간 -/
  | asbestosSurvey
  /-- 바. 안전보건관리담당자: 신규 해당없음(-), 보수 8시간 -/
  | safetyHealthManager
  /-- 사. 안전검사기관, 자율안전검사기관 종사자: 신규 34시간, 보수 24시간 -/
  | inspectionAgency
  deriving DecidableEq, Repr

def dutyInitialHours : DutyRole → Option Nat
  | .orgHead => some 6
  | .safetyOfficer => some 34
  | .healthOfficer => some 34
  | .constructionGuidance => some 34
  | .asbestosSurvey => some 34
  | .safetyHealthManager => none
  | .inspectionAgency => some 34

def dutyRefresherHours : DutyRole → Nat
  | .orgHead => 6
  | .safetyOfficer => 24
  | .healthOfficer => 24
  | .constructionGuidance => 24
  | .asbestosSurvey => 24
  | .safetyHealthManager => 8
  | .inspectionAgency => 24

/-- 별표 4 제3호: 특수형태근로종사자 안전보건교육(제95조제1항 관련). -/
def specialContractInitialHours : Nat := 2
def specialContractIntermittentInitialHours : Nat := 1
def specialContractSpecialHours : Nat := 16
def specialContractSpecialIntermittentHours : Nat := 2

/-- 별표 4 제3호 가목 괄호: 특별교육 실시 시 최초 노무제공 시 교육 면제. -/
def specialContractInitialRequiredHours (isIntermittent : Bool) (completedSpecial : Bool) : Nat :=
  if completedSpecial then 0
  else if isIntermittent then specialContractIntermittentInitialHours
  else specialContractInitialHours

/-- 별표 4 제4호: 검사원 성능검사 교육(제131조제2항 관련): 28시간 이상. -/
def inspectorPerformanceHours : Nat := 28

/-- 별표 4 비고 3 적용 가능 과정 여부(EDU-04: 제1호 가~라목 및 제1호의2만 해당, 마목 건설업 기초교육 제외). -/
def isNote3EligibleCourse : WorkerCourse → Bool
  | .constructionBasic => false
  | _ => true

/-- 별표 4 제1호 비고 3 / 제1호의2 비고: 2분의 1 감경 적용 대상 사업주 전제조건(AD-07). -/
def note3HalfEligible (course : WorkerCourse) (isDecreeBp1Item1 : Bool)
    (isWholesaleOrAccommFood : Bool) (workers : Nat) : Bool :=
  isNote3EligibleCourse course &&
  (isDecreeBp1Item1 || (isWholesaleOrAccommFood && decide (workers < 50)))

/-- 별표 4 비고 3 적용 후 최소 교육시간(분 단위, 1시간=60분 → 50% = 30분 무절삭, EDU-02). -/
def effectiveNote3MinMinutes (course : WorkerCourse) (baseHours : Nat)
    (isDecreeBp1Item1 : Bool) (isWholesaleOrAccommFood : Bool) (workers : Nat) : Nat :=
  let baseMins := baseHours * 60
  if note3HalfEligible course isDecreeBp1Item1 isWholesaleOrAccommFood workers then
    baseMins / 2
  else
    baseMins

/-- 시행규칙 제27조제1항: 전년도 무재해 사업장 근로자 정기교육 면제 상한(분 단위, 50% 범위). -/
def rule27_1_maxExemptMinutes (baseHours : Nat) (priorYearAccidentFree : Bool) : Nat :=
  if priorYearAccidentFree then (baseHours * 60) / 2 else 0

/-- 시행규칙 제27조제1항: 전년도 무재해 감면 후 최소 실시 시간(분 단위). -/
def rule27_1_minRequiredMinutes (baseHours : Nat) (priorYearAccidentFree : Bool) : Nat :=
  baseHours * 60 - rule27_1_maxExemptMinutes baseHours priorYearAccidentFree

/-- 시행규칙 제27조제5항제1호(채용 시 교육, EDU-03):
    한국표준산업분류 세분류 동일 업종 6개월 이상 근무경험 ∧ 이직 후 1년(12개월) 이내 채용. -/
def rule27_5_1_hiringEligible (sameKsicSubclass : Bool) (expMonths : Nat)
    (sinceLeaveMonths : Nat) : Bool :=
  sameKsicSubclass && decide (6 ≤ expMonths) && decide (sinceLeaveMonths ≤ 12)

def rule27_5_1_hiringMinMinutes (dur : ContractDuration) (sameKsicSubclass : Bool)
    (expMonths : Nat) (sinceLeaveMonths : Nat) : Nat :=
  let baseMins := hiringMinutes dur
  if rule27_5_1_hiringEligible sameKsicSubclass expMonths sinceLeaveMonths then
    baseMins / 2
  else
    baseMins

/-- 시행규칙 제27조제5항제2호(특별교육, EDU-03):
    별표 5 특별교육 대상작업 6개월 이상 경험 ∧ (가목: 이직 후 1년 이내 동일 작업 ∨ 나목: 동일 사업장 타 작업 배치 후 1년 이내 동일 작업 복귀). -/
inductive SpecialReturnPath where
  /-- 가목: 이직 후 1년 이내 채용되어 이직 전과 동일한 특별교육 대상작업에 종사 -/
  | rehireAfterLeave
  /-- 나목: 같은 사업장 내 다른 작업에 배치된 후 1년 이내에 배치 전과 동일한 특별교육 대상작업에 종사 -/
  | sameWorkplaceReassign
  deriving DecidableEq, Repr

def rule27_5_2_specialEligible (sameSpecialTask : Bool) (expMonths : Nat)
    (_path : SpecialReturnPath) (gapMonths : Nat) : Bool :=
  sameSpecialTask && decide (6 ≤ expMonths) && decide (gapMonths ≤ 12)

def rule27_5_2_specialMinMinutes (kind : SpecialEduKind) (sameSpecialTask : Bool)
    (expMonths : Nat) (path : SpecialReturnPath) (gapMonths : Nat) : Nat :=
  let baseMins := workerSpecialMinutes kind
  if rule27_5_2_specialEligible sameSpecialTask expMonths path gapMonths then
    baseMins / 2
  else
    baseMins

theorem hiringDay_tiles_from_1 :
    Cond.tilesFrom 1 (hiringContractDayTable.map EduBracket.cond) = true := by
  decide

theorem hiringDay_exactly_one (days : Nat) (hd : 1 ≤ days) :
    ((hiringContractDayTable.map EduBracket.cond).filter (fun c => Cond.holds c days)).length = 1 :=
  Cond.tilesFrom_exactly_one 1 (hiringContractDayTable.map EduBracket.cond) hiringDay_tiles_from_1 days hd

theorem hiring_hours_strictly_increasing :
    hiringHours .dailyOrUpToOneWeek < hiringHours .overOneWeekUpToOneMonth ∧
    hiringHours .overOneWeekUpToOneMonth < hiringHours .otherOrIndefinite := by
  decide

theorem taskChangeDay_tiles_from_1 :
    Cond.tilesFrom 1 (taskChangeDayTable.map EduBracket.cond) = true := by
  decide

theorem taskChangeDay_exactly_one (days : Nat) (hd : 1 ≤ days) :
    ((taskChangeDayTable.map EduBracket.cond).filter (fun c => Cond.holds c days)).length = 1 :=
  Cond.tilesFrom_exactly_one 1 (taskChangeDayTable.map EduBracket.cond) taskChangeDay_tiles_from_1 days hd

theorem special_split_sums_to_16 :
    specialSplitInitialHours + specialSplitRemainderHours = workerSpecialHours .regularFull := by
  decide

theorem special_split_consistent_supervisor_and_specialContract :
    specialSplitInitialHours + specialSplitRemainderHours = supervisorEdu.specialFull ∧
    specialSplitInitialHours + specialSplitRemainderHours = specialContractSpecialHours := by
  decide

theorem rule26_1_special_deemed_hiring_and_taskChange :
    deemedFulfilledBySpecial true .hiring = true ∧
    deemedFulfilledBySpecial true .taskChange = true ∧
    deemedFulfilledBySpecial true .regular = false ∧
    deemedFulfilledBySpecial false .hiring = false := by
  decide

theorem workerRegular_halfYear_bounds (g : WorkerRegularGroup) :
    6 ≤ workerRegularHalfYearHours g ∧ workerRegularHalfYearHours g ≤ 12 := by
  cases g <;> decide

theorem duty_initial_ge_refresher (r : DutyRole) :
    match dutyInitialHours r with
    | none => r = .safetyHealthManager ∧ dutyRefresherHours r = 8
    | some init => dutyRefresherHours r ≤ init := by
  cases r <;> simp [dutyInitialHours, dutyRefresherHours]

/-- EDU-02 검증: 1시간(60분) 교육도 50% 감경 시 정확히 30분(≠ 0)이며 모든 정수 시간의 절반이 정확히 2배 복원됨. -/
theorem half_minute_exact_for_all_hours (h : Nat) :
    2 * ((h * 60) / 2) = h * 60 := by
  omega

theorem one_hour_half_is_30_minutes :
    effectiveNote3MinMinutes .hiring 1 true false 10 = 30 ∧
    rule27_5_1_hiringMinMinutes .dailyOrUpToOneWeek true 6 12 = 30 := by
  decide

/-- EDU-04 검증: 건설업 기초안전·보건교육(마목)에는 비고 3 감경이 적용되지 않음. -/
theorem note3_excludes_construction_basic (b1 b2 : Bool) (w : Nat) :
    effectiveNote3MinMinutes .constructionBasic constructionBasicHours b1 b2 w =
    constructionBasicHours * 60 := by
  simp [effectiveNote3MinMinutes, note3HalfEligible, isNote3EligibleCourse]

theorem note3_precondition_required (course : WorkerCourse) (baseHours workers : Nat)
    (h50 : 50 ≤ workers) :
    effectiveNote3MinMinutes course baseHours false true workers = baseHours * 60 := by
  simp only [effectiveNote3MinMinutes, note3HalfEligible, Bool.false_or, Bool.true_and]
  have hlt : ¬(workers < 50) := by omega
  simp [hlt]

theorem rule27_1_accident_blocks_exemption (baseHours : Nat) :
    rule27_1_maxExemptMinutes baseHours false = 0 ∧
    rule27_1_minRequiredMinutes baseHours false = baseHours * 60 := by
  simp [rule27_1_maxExemptMinutes, rule27_1_minRequiredMinutes]

theorem rule27_1_accidentFree_exact_half (baseHours : Nat) :
    2 * rule27_1_minRequiredMinutes baseHours true = baseHours * 60 := by
  simp only [rule27_1_minRequiredMinutes, rule27_1_maxExemptMinutes, ↓reduceIte]
  omega

theorem rule27_5_1_requires_same_ksic_and_tenure (dur : ContractDuration)
    (exp gap : Nat) :
    rule27_5_1_hiringMinMinutes dur false exp gap = hiringMinutes dur := by
  simp [rule27_5_1_hiringMinMinutes, rule27_5_1_hiringEligible]

theorem rule27_5_2_requires_same_task_and_tenure (kind : SpecialEduKind)
    (path : SpecialReturnPath) (exp gap : Nat) (hfail : exp < 6 ∨ 12 < gap) :
    rule27_5_2_specialMinMinutes kind true exp path gap = workerSpecialMinutes kind := by
  simp only [rule27_5_2_specialMinMinutes, rule27_5_2_specialEligible, Bool.true_and]
  have hf : (decide (6 ≤ exp) && decide (gap ≤ 12)) = false := by
    rcases hfail with h1 | h2
    · have : ¬(6 ≤ exp) := by omega
      simp [this]
    · have : ¬(gap ≤ 12) := by omega
      simp [this]
  simp [hf]

theorem specialContract_special_exempts_initial (isInterm : Bool) :
    specialContractInitialRequiredHours isInterm true = 0 := by
  simp [specialContractInitialRequiredHours]

end Osh.Rule.Byeolpyo4
