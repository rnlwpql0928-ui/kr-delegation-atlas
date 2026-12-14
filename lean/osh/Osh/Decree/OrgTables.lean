import Osh.Core.Threshold
import Osh.Rule.Byeolpyo2
import Osh.Org.System

/-!
# 산업안전보건법 시행령 별표 2·3·5·9 및 시행규칙 별표 2 — 교차 표 정합성·위계 증명

- `@source` `KR:decree:003786:20261208#byeolpyo-2`, `#byeolpyo-3`, `#byeolpyo-5`, `#byeolpyo-9`,
  `KR:rule:007364:20261208#byeolpyo-2`, `KR:decree:003786:20261208#16-2`, `#52-0`
- 원문 파일:
  - `upstream/attached/292361_20261208/2.json` (47/47줄 전문, `<개정 2024. 6. 25.>`)
  - `upstream/attached/292361_20261208/3.json` (1~154줄 검증분, `<개정 2024. 6. 25.>`)
  - `upstream/attached/292361_20261208/5.json` (164/164줄 전문, `<개정 2024. 6. 25.>`)
  - `upstream/attached/292361_20261208/9.json` (49/49줄 전문, `<개정 2024. 6. 25.>`)
  - `upstream/attached/292611_20261208/2.json` (21/21줄 전문, `<개정 2024. 6. 28.>`)
- 보완 사항(COS 교차 검수 TAB-01·TAB-02·TAB-05 반영):
  - TAB-01: 영 별표 3 제37호(부동산업) 중 `부동산 관리업`은 일반 그룹(50명 이상 1,000명 미만)에 포함되고,
    `부동산 관리업 제외 제37호`와 `제40호 사진처리업`이 예외 그룹(100명 이상 1,000명 미만)에 배정되어 분류 공백 0건.
  - TAB-02: 영 별표 5 제35호(사진처리업) 예외 구간표(`healthBp5Group3PhotoExceptionConds`: [0,100), [100,5000), [5000,∞)) 추가 및 분할 증명.
  - TAB-05: 영 별표 5 제44호(건설업 보건관리자) 공사금액 기준과 상시근로자 수 기준의 통합 함수(`constHealthOfficerCombined`) 추가.
-/

namespace Osh.Decree.OrgTables

open Osh
open Osh.Rule.Byeolpyo2
open Osh.Org.System

/-- 비건설 업종을 영 별표 2(안전보건관리책임자), 영 별표 9(산보위), 규칙 별표 2(관리규정)의
    교차 문턱 구조에 따라 세분한 유형. -/
inductive NonConstClass where
  /-- 영 별표 2(50명) ∩ 영 별표 9(50명): 토사석 광업, 목재·나무제품(가구제외), 화학물질·화학제품(의약품·세제·화장품·광택제·화학섬유 제외),
      비금속 광물제품, 1차 금속, 금속가공제품(기계·가구 제외), 자동차·트레일러, 기타 기계·장비(사무용 제외), 기타 운송장비(전투용 차량 제외) -/
  | highRisk50Both
  /-- 영 별표 9 제3호 괄호 제외: 세제, 화장품 및 광택제 제조업과 화학섬유 제조업 (영 별표 2: 50명, 영 별표 9: 100명) -/
  | chemExcludedFromBp9
  /-- 영 별표 9 제8호 괄호 제외: 사무용 기계 및 장비 제조업 (영 별표 2: 50명, 영 별표 9: 100명) -/
  | officeMachExcludedFromBp9
  /-- 영 별표 9 제9호 괄호 제외: 전투용 차량 제조업 (영 별표 2: 50명, 영 별표 9: 100명) -/
  | combatVehExcludedFromBp9
  /-- 영 별표 2 50명(식료품·음료, 펄프·종이, 코크스·연탄·석유정제, 의약품, 고무·플라스틱, 전자부품·컴퓨터·영상·음향·통신,
      의료·정밀·광학·시계, 전기장비, 가구, 기타 제품, 서적·잡지·인쇄물 출판, 해체·선별·원료재생, 자동차 종합·전문 수리업)이나 영 별표 9는 제21호(100명) -/
  | bp2Only50
  /-- 저위험 11개 업종(규칙 별표 2 1~10호, 영 별표 2 23~32호, 영 별표 9 10~19호): 3표 모두 300명 -/
  | lowHazard11 (ind : RegIndustry)
  /-- 그 밖의 일반 비건설 사업(규칙 별표 2 11호, 영 별표 2 34호, 영 별표 9 21호): 3표 모두 100명 -/
  | generalOther
  deriving DecidableEq, Repr

/-- 비건설 업종의 시행령 별표 2(안전보건관리책임자) 상시근로자 문턱(명). -/
def orgHeadMinWorkers : NonConstClass → Nat
  | .highRisk50Both => 50
  | .chemExcludedFromBp9 => 50
  | .officeMachExcludedFromBp9 => 50
  | .combatVehExcludedFromBp9 => 50
  | .bp2Only50 => 50
  | .lowHazard11 .other => 100
  | .lowHazard11 _ => 300
  | .generalOther => 100

/-- 비건설 업종의 시행령 별표 9(산업안전보건위원회) 상시근로자 문턱(명). -/
def committeeMinWorkers : NonConstClass → Nat
  | .highRisk50Both => 50
  | .chemExcludedFromBp9 => 100
  | .officeMachExcludedFromBp9 => 100
  | .combatVehExcludedFromBp9 => 100
  | .bp2Only50 => 100
  | .lowHazard11 .other => 100
  | .lowHazard11 _ => 300
  | .generalOther => 100

/-- 비건설 업종의 시행규칙 별표 2(안전보건관리규정) 상시근로자 문턱(명). -/
def regClassMinWorkers : NonConstClass → Nat
  | .lowHazard11 ind => regMinWorkers ind
  | _ => 100

def requiresOrgHead (c : NonConstClass) (w : Nat) : Bool :=
  decide (orgHeadMinWorkers c ≤ w)

def requiresCommittee (c : NonConstClass) (w : Nat) : Bool :=
  decide (committeeMinWorkers c ≤ w)

def requiresReg (c : NonConstClass) (w : Nat) : Bool :=
  decide (regClassMinWorkers c ≤ w)

/-- 건설업 공사금액 문턱(단위: 억원). -/
def constOrgHeadEok : Nat := 20
def constSupervisorEok : Nat := 20
def constSafetyPrimeEok : Nat := 50
def constSafetySubEok : Nat := 100
def constCommitteeGeneralEok : Nat := 120
def constCommitteeCivilEok : Nat := 150
def constHealthGeneralEok : Nat := 800
def constHealthCivilEok : Nat := 1000

/-- 영 별표 5 제44호(건설업 보건관리자): 공사금액 기준 및 추가 인원 산식(1,400억원 증가마다 +1명). -/
def constHealthOfficerByAmount (isCivil : Bool) (amountEok : Nat) : Nat :=
  let base := if isCivil then constHealthCivilEok else constHealthGeneralEok
  if amountEok < base then 0
  else 1 + (amountEok - base) / 1400

/-- 영 별표 5 제44호(건설업 보건관리자): 상시근로자 수 기준(600명 이상 1명 + 600명 추가마다 +1명). -/
def constHealthOfficerByWorkers (workers : Nat) : Nat :=
  if workers < 600 then 0
  else 1 + (workers - 600) / 600

/-- 영 별표 5 제44호 통합 기준(TAB-05): 공사금액 기준 또는 상시근로자 수 기준 중 큰 최소 인원. -/
def constHealthOfficerCombined (isCivil : Bool) (amountEok workers : Nat) : Nat :=
  max (constHealthOfficerByAmount isCivil amountEok) (constHealthOfficerByWorkers workers)

/-- 영 별표 3 제1~27호(안전관리자): [0, 50) 미대상, [50, 500) 1명 이상, [500, ∞) 2명 이상. -/
def safetyBp3Group1Conds : List Cond :=
  [[(.lt, 50)], [(.ge, 50), (.lt, 500)], [(.ge, 500)]]

/-- 영 별표 3 제28~48호 일반(제37호 중 부동산 관리업 포함; 부동산 관리업 외 제37호 및 제40호 사진처리업 제외):
    [0, 50) 미대상, [50, 1000) 1명 이상, [1000, ∞) 2명 이상(TAB-01). -/
def safetyBp3Group2GeneralConds : List Cond :=
  [[(.lt, 50)], [(.ge, 50), (.lt, 1000)], [(.ge, 1000)]]

/-- 영 별표 3 제37호(부동산 관리업 제외) 및 제40호(사진처리업) 예외:
    [0, 100) 미대상, [100, 1000) 1명 이상, [1000, ∞) 2명 이상(TAB-01). -/
def safetyBp3Group2ExceptionConds : List Cond :=
  [[(.lt, 100)], [(.ge, 100), (.lt, 1000)], [(.ge, 1000)]]

/-- 영 별표 5 제1~22호(보건관리자): [0, 50) 0명, [50, 500) 1명, [500, 2000) 2명, [2000, ∞) 2명(자격 가중). -/
def healthBp5Group1Conds : List Cond :=
  [[(.lt, 50)], [(.ge, 50), (.lt, 500)], [(.ge, 500), (.lt, 2000)], [(.ge, 2000)]]

/-- 영 별표 5 제23호(그 밖의 제조업): [0, 50) 0명, [50, 1000) 1명, [1000, 3000) 2명, [3000, ∞) 2명(자격 가중). -/
def healthBp5Group2Conds : List Cond :=
  [[(.lt, 50)], [(.ge, 50), (.lt, 1000)], [(.ge, 1000), (.lt, 3000)], [(.ge, 3000)]]

/-- 영 별표 5 제24~43호(제35호 사진처리업 제외): [0, 50) 0명, [50, 5000) 1명, [5000, ∞) 2명(자격 가중). -/
def healthBp5Group3GeneralConds : List Cond :=
  [[(.lt, 50)], [(.ge, 50), (.lt, 5000)], [(.ge, 5000)]]

/-- 영 별표 5 제35호(사진처리업) 예외(TAB-02): [0, 100) 0명, [100, 5000) 1명, [5000, ∞) 2명(자격 가중). -/
def healthBp5Group3PhotoExceptionConds : List Cond :=
  [[(.lt, 100)], [(.ge, 100), (.lt, 5000)], [(.ge, 5000)]]

theorem lowHazard11_identical_across_3_tables :
    lowHazardIndustries.all (fun i =>
      decide (orgHeadMinWorkers (.lowHazard11 i) = 300) &&
      decide (committeeMinWorkers (.lowHazard11 i) = 300) &&
      decide (regClassMinWorkers (.lowHazard11 i) = 300)) = true := by
  decide

theorem orgHead_le_reg_all_nonConst (c : NonConstClass) :
    orgHeadMinWorkers c ≤ regClassMinWorkers c := by
  cases c with
  | lowHazard11 ind =>
    cases ind <;> decide
  | _ => decide

theorem reg_implies_orgHead (c : NonConstClass) (w : Nat)
    (h : requiresReg c w = true) : requiresOrgHead c w = true := by
  have hle := orgHead_le_reg_all_nonConst c
  simp only [requiresReg, requiresOrgHead, decide_eq_true_eq] at h ⊢
  omega

theorem orgHead_le_committee_all_nonConst (c : NonConstClass) :
    orgHeadMinWorkers c ≤ committeeMinWorkers c := by
  cases c with
  | lowHazard11 ind =>
    cases ind <;> decide
  | _ => decide

theorem committee_implies_orgHead (c : NonConstClass) (w : Nat)
    (h : requiresCommittee c w = true) : requiresOrgHead c w = true := by
  have hle := orgHead_le_committee_all_nonConst c
  simp only [requiresCommittee, requiresOrgHead, decide_eq_true_eq] at h ⊢
  omega

theorem committee_le_reg_all_nonConst (c : NonConstClass) :
    committeeMinWorkers c ≤ regClassMinWorkers c := by
  cases c with
  | lowHazard11 ind =>
    cases ind <;> decide
  | _ => decide

theorem reg_implies_committee (c : NonConstClass) (w : Nat)
    (h : requiresReg c w = true) : requiresCommittee c w = true := by
  have hle := committee_le_reg_all_nonConst c
  simp only [requiresReg, requiresCommittee, decide_eq_true_eq] at h ⊢
  omega

/-- 영 별표 9 제3·8·9호 괄호 제외 업종은 50~99명 구간에서 안전보건관리책임자는 필수이나 산보위는 비대상. -/
theorem bp9_exclusions_strict_gap (w : Nat) (hlo : 50 ≤ w) (hhi : w < 100) :
    requiresOrgHead .chemExcludedFromBp9 w = true ∧
    requiresCommittee .chemExcludedFromBp9 w = false ∧
    requiresOrgHead .officeMachExcludedFromBp9 w = true ∧
    requiresCommittee .officeMachExcludedFromBp9 w = false ∧
    requiresOrgHead .combatVehExcludedFromBp9 w = true ∧
    requiresCommittee .combatVehExcludedFromBp9 w = false := by
  have h1 : decide (50 ≤ w) = true := decide_eq_true (by omega)
  have h2 : decide (100 ≤ w) = false := decide_eq_false (by omega)
  simp only [requiresOrgHead, requiresCommittee, orgHeadMinWorkers, committeeMinWorkers]
  exact ⟨h1, h2, h1, h2, h1, h2⟩

theorem construction_threshold_strict_hierarchy :
    constOrgHeadEok = constSupervisorEok ∧
    constSupervisorEok < constSafetyPrimeEok ∧
    constSafetyPrimeEok < constSafetySubEok ∧
    constSafetySubEok < constCommitteeGeneralEok ∧
    constCommitteeGeneralEok = dedicatedSafetyThreshold .constructionGeneral ∧
    constCommitteeGeneralEok < constCommitteeCivilEok ∧
    constCommitteeCivilEok = dedicatedSafetyThreshold .constructionCivil ∧
    constCommitteeCivilEok < constHealthGeneralEok ∧
    constHealthGeneralEok < constHealthCivilEok := by
  decide

theorem const_health_officer_amount_monotone (isCivil : Bool) {a1 a2 : Nat} (hle : a1 ≤ a2) :
    constHealthOfficerByAmount isCivil a1 ≤ constHealthOfficerByAmount isCivil a2 := by
  cases isCivil with
  | false =>
    unfold constHealthOfficerByAmount
    simp only [Bool.false_eq_true, ↓reduceIte]
    split <;> split
    · exact Nat.le_refl 0
    · exact Nat.zero_le _
    · omega
    · have hsub : a1 - constHealthGeneralEok ≤ a2 - constHealthGeneralEok := by omega
      have hdiv := Nat.div_le_div_right (c := 1400) hsub
      omega
  | true =>
    unfold constHealthOfficerByAmount
    simp only [↓reduceIte]
    split <;> split
    · exact Nat.le_refl 0
    · exact Nat.zero_le _
    · omega
    · have hsub : a1 - constHealthCivilEok ≤ a2 - constHealthCivilEok := by omega
      have hdiv := Nat.div_le_div_right (c := 1400) hsub
      omega

theorem const_health_officer_workers_monotone {w1 w2 : Nat} (hle : w1 ≤ w2) :
    constHealthOfficerByWorkers w1 ≤ constHealthOfficerByWorkers w2 := by
  unfold constHealthOfficerByWorkers
  split <;> split
  · exact Nat.le_refl 0
  · exact Nat.zero_le _
  · omega
  · have hsub : w1 - 600 ≤ w2 - 600 := by omega
    have hdiv := Nat.div_le_div_right (c := 600) hsub
    omega

theorem const_health_officer_combined_ge_both (isCivil : Bool) (a w : Nat) :
    constHealthOfficerByAmount isCivil a ≤ constHealthOfficerCombined isCivil a w ∧
    constHealthOfficerByWorkers w ≤ constHealthOfficerCombined isCivil a w := by
  unfold constHealthOfficerCombined
  exact ⟨Nat.le_max_left _ _, Nat.le_max_right _ _⟩

theorem safetyBp3_all_groups_tile :
    Cond.tiles safetyBp3Group1Conds = true ∧
    Cond.tiles safetyBp3Group2GeneralConds = true ∧
    Cond.tiles safetyBp3Group2ExceptionConds = true := by
  decide

theorem healthBp5_all_groups_tile :
    Cond.tiles healthBp5Group1Conds = true ∧
    Cond.tiles healthBp5Group2Conds = true ∧
    Cond.tiles healthBp5Group3GeneralConds = true ∧
    Cond.tiles healthBp5Group3PhotoExceptionConds = true := by
  decide

end Osh.Decree.OrgTables
