import BldFire.Core.Cond

/-
@source doc=소방시설 설치 및 관리에 관한 법률 시행령 별표4 mst=290451 ef_yd=20261002 pdf_sha256=865d409a46a8f52bbe4c45e83329b9c8f6d826dbb13b45141ecc77ff502a572e text=src/pdf/fire_decree_bp4.txt(pdftotext -layout)
-/

/-!
# 소방시설법 시행령 별표 4 — 설치 의무 칸 사이의 경계(F1 ③)와 범위·잣대 어긋남(F1 ②)

별표 4는 시설마다 「다음의 어느 하나에 해당하는 것」으로 칸을 나열한다. 칸 하나는 의무가 생기는 계기다.
의무 칸에서 「아무 칸에도 안 걸림」은 그 시설 의무가 없다는 뜻이라 그 자체로 결함이 아니다. 그래서 여기서는
다음만 본다.

- 문턱 짝(③): 같은 잣대를 한쪽은 「미만」, 다른 쪽은 「이상」으로 나눈 두 칸(서로 다른 시설일 수 있음)이
  빈틈·겹침 없이 맞물리는가. 맞물리면 모든 값에 대해 정리로 남긴다.
- 잣대 어긋남: 짝처럼 보이는 두 칸이 서로 다른 잣대(연면적 / 해당 용도 바닥면적 합계)를 쓰거나, 예외가
  한쪽에만 있어 둘 다 안 걸리는 값이 생기는가. 생기면 반례를 보인다.
- 범위 역전: 더 큰 값이 더 좁은 범위(「해당 층」)의 의무만 받는 경우가 있는가. 있으면 두 경우를 보인다.

칸마다 원문 발췌(`quote`)를 단다. `…`는 발췌 조각 사이 생략이다. 잣대 번호는 묶음마다 따로 정한다.
-/

namespace BldFire.Fire
open BldFire

/-- 설치 범위: 모든 층 / 해당 층 / 해당 부분 / 그 시설(범위 말 없음). -/
def S_ALL : Nat := 0
def S_FLOOR : Nat := 1
def S_PART : Nat := 2
def S_SITE : Nat := 3

structure IRow where
  key : String
  facility : String
  scope : Nat
  cond : Cond
  quote : String
  deriving Repr, Inhabited

def conds (rs : List IRow) : List Cond := rs.map (·.cond)

def A (m : Nat) (c : Cmp) (t : Nat) : Cond := .atom ⟨m, c, t⟩

/-! ## 묶음 1. 지하 차고·주차장 200㎡ — 경보 칸 짝
잣대 0 = 건축물의 지하에 설치된 차고 또는 주차장으로 사용되는 면적의 합계(㎡). -/

def alarmEmergency5 : IRow :=
  ⟨"별표4 2.나.5)", "비상경보설비", S_ALL, A 0 .lt 200,
   "건축물의 지하에 차고ㆍ주차장이 설치된 경우로서 차고 또는 주차장으로 사용되는 면적의 합계가 200㎡ 미만인 경우에는 해당 건축물의 모든 층"⟩
def detector15 : IRow :=
  ⟨"별표4 2.다.15)", "자동화재탐지설비", S_ALL, A 0 .ge 200,
   "건축물의 지하에 차고ㆍ주차장이 설치된 경우로서 차고 또는 주차장으로 사용되는 면적의 합계가 200㎡ 이상인 경우에는 해당 건축물의 모든 층"⟩
def single6 : IRow :=
  ⟨"별표4 2.가.6)", "단독경보형 감지기", S_PART, A 0 .lt 200,
   "건축물의 지하에 차고ㆍ주차장이 설치된 경우로서 차고 또는 주차장으로 사용되는 면적의 합계가 200㎡ 미만인 경우에는 해당 차고ㆍ주차장 부분"⟩

/-- 비상경보설비 5)와 자동화재탐지설비 15)는 모든 면적에서 정확히 하나만 걸린다(경계 200에서 닫힘). -/
theorem parkingAlarm_pair : checkAll (conds [alarmEmergency5, detector15]) exactlyOne = true := by decide +kernel
theorem parkingAlarm_pair_all (e : Env) : exactlyOne (sig (conds [alarmEmergency5, detector15]) e) = true :=
  checkAll_sound _ _ parkingAlarm_pair e
/-- 단독경보형 감지기 6)과 자동화재탐지설비 15)도 같은 경계로 맞물린다. -/
theorem parkingSingle_pair : checkAll (conds [single6, detector15]) exactlyOne = true := by decide +kernel

/-! ## 묶음 2. 지하·내부 차고·주차장 200㎡ — 소화 칸 짝
잣대 0 = 차고 또는 주차 용도 면적의 합계(㎡). 입력 칸 0 = 「50세대 미만 연립주택 및 다세대주택」.
물분무등소화설비 3)은 「건축물의 내부에 설치된」, 연결살수설비 5)는 「건축물의 지하에 … 설치된 경우」라고
적혀 있다(지하는 내부의 일부). 여기서는 지하 주차장 하나를 두고 두 칸을 본다. -/

def waterSpray3 : IRow :=
  ⟨"별표4 1.바.3)", "물분무등소화설비", S_PART, .and (A 0 .ge 200) (.not (.flag 0)),
   "건축물의 내부에 설치된 차고ㆍ주차장으로서 차고 또는 주차의 용도로 사용되는 면적의 합계가 200㎡ 이상인 경우 해당 부분(50세대 미만 연립주택 및 다세대주택은 제외한다)"⟩
def sprinklerConn5 : IRow :=
  ⟨"별표4 5.다.5)", "연결살수설비", S_PART, A 0 .lt 200,
   "건축물의 지하에 차고ㆍ주차장이 설치된 경우로서 차고 또는 주차장으로 사용되는 면적의 합계가 200㎡ 미만인 경우에는 해당 차고ㆍ주차장 부분"⟩

/-- 두 칸은 겹치지 않는다. -/
theorem parkingSuppress_noOverlap : checkAll (conds [waterSpray3, sprinklerConn5]) atMostOne = true := by decide +kernel
/-- 두 칸만 보면 빈틈이 있다. -/
theorem parkingSuppress_gap : checkAll (conds [waterSpray3, sprinklerConn5]) atLeastOne = false := by decide +kernel
/-- 반례: 50세대 미만 연립·다세대(칸 0 참)의 지하 주차장 300㎡ — 1.바.3)과 5.다.5) 두 칸만 보면 둘 다 안 걸린다. -/
theorem parkingSuppress_w : sig (conds [waterSpray3, sprinklerConn5]) ⟨[300], [true]⟩ = [false, false] := by decide +kernel

/-- 연결살수설비 5.다.2): 지하층(피난층으로 주된 출입구가 도로와 접한 경우 제외, 입력 칸 1 거짓) 바닥면적 합계 150㎡ 이상. -/
def sprinklerConn2 : IRow :=
  ⟨"별표4 5.다.2)", "연결살수설비", S_ALL, .and (A 0 .ge 150) (.not (.flag 1)),
   "지하층(피난층으로 주된 출입구가 도로와 접한 경우는 제외한다)으로서 바닥면적의 합계가 150㎡ 이상인 경우에는 지하층의 모든 층"⟩

/-- 일반 지하층(피난층·도로 접함 아님, 입력 칸 1 거짓)에서는 연결살수설비 5.다.2)가 150㎡ 이상 구간을 덮어 의무 빈칸이 없다. -/
theorem parkingSuppress_covered_by_5da2 :
    checkAll (conds [waterSpray3, sprinklerConn5, { sprinklerConn2 with cond := A 0 .ge 150 }]) atLeastOne = true := by decide +kernel
/-- 반례 구간(300㎡, 50세대 미만 연립·다세대, 일반 지하층)은 5.다.2)가 참이다. -/
theorem parkingSuppress_5da2_w :
    sig (conds [waterSpray3, sprinklerConn5, sprinklerConn2]) ⟨[300], [true, false]⟩ = [false, false, true] := by decide +kernel

/-! ## 묶음 3. 조산원·산후조리원 600㎡ — 스프링클러 ↔ 간이스프링클러
잣대 0 = 조산원·산후조리원 용도로 사용되는 시설의 바닥면적의 합계, 잣대 1 = 연면적(㎡). -/

def sprinkler5ga : IRow :=
  ⟨"별표4 1.라.5)가)", "스프링클러설비", S_ALL, A 0 .ge 600,
   "다음의 어느 하나에 해당하는 용도로 사용되는 시설의 바닥면적의 합계가 600㎡ 이상인 것은 모든 층 … 근린생활시설 중 조산원 및 산후조리원"⟩
def simple2da : IRow :=
  ⟨"별표4 1.마.2)다)", "간이스프링클러설비", S_SITE, A 1 .lt 600,
   "조산원 및 산후조리원으로서 연면적 600㎡ 미만인 시설"⟩
/-- 같은 칸을 한 잣대(잣대 0)로 읽은 것 — 비교용. -/
def simple2da_sameMeasure : IRow := { simple2da with cond := A 0 .lt 600 }

/-- 한 잣대로 읽으면 600에서 정확히 맞물린다. -/
theorem midwife_sameMeasure : checkAll (conds [sprinkler5ga, simple2da_sameMeasure]) exactlyOne = true := by decide +kernel
/-- 원문 잣대대로(바닥면적 합계 / 연면적) 읽으면 빈틈이 생긴다. -/
theorem midwife_gap : checkAll (conds [sprinkler5ga, simple2da]) atLeastOne = false := by decide +kernel
/-- 반례: 조산원 용도 바닥면적 합계 500㎡, 연면적 700㎡(다른 용도가 섞인 건축물) — 두 칸 모두 안 걸린다.
바닥면적 합계 ≤ 연면적이라 있을 수 있는 값이다. -/
theorem midwife_w : sig (conds [sprinkler5ga, simple2da]) ⟨[500, 700], []⟩ = [false, false] := by decide +kernel

/-! ## 묶음 4. 300㎡·600㎡ 계단 — 정신의료기관·노유자·숙박(경계 닫힘)
잣대 0 = 해당 용도로 사용되는 바닥면적의 합계. 입력 칸 0 = 창살 설치(화재 시 자동으로 열리는 것 제외).
「300㎡ 미만이고 창살」 칸은 창살이 있을 때만 걸린다. 여기서는 계단 문턱(300·600)이 빈틈·겹침 없이 이어지는지
본다(창살 칸 0을 참으로 두면 정확히 하나). -/

def sp5na : IRow := ⟨"별표4 1.라.5)나)", "스프링클러설비", S_ALL, A 0 .ge 600, "의료시설 중 정신의료기관"⟩
def simple3na : IRow :=
  ⟨"별표4 1.마.3)나)", "간이스프링클러설비", S_SITE, .and (A 0 .ge 300) (A 0 .lt 600),
   "정신의료기관 또는 의료재활시설로 사용되는 바닥면적의 합계가 300㎡ 이상 600㎡ 미만인 시설"⟩
def simple3da : IRow :=
  ⟨"별표4 1.마.3)다)", "간이스프링클러설비", S_SITE, .and (A 0 .lt 300) (.flag 0),
   "정신의료기관 또는 의료재활시설로 사용되는 바닥면적의 합계가 300㎡ 미만이고, 창살"⟩

theorem mental_noOverlap : checkAll (conds [sp5na, simple3na, simple3da]) atMostOne = true := by decide +kernel
/-- 창살이 있으면(칸 0 참) 모든 면적에서 정확히 하나. -/
theorem mental_withBars : checkAll (conds [sp5na, simple3na, { simple3da with cond := A 0 .lt 300 }]) exactlyOne = true := by
  decide +kernel

def sp5ra : IRow := ⟨"별표4 1.라.5)라)", "스프링클러설비", S_ALL, A 0 .ge 600, "노유자 시설"⟩
def simple5na : IRow :=
  ⟨"별표4 1.마.5)나)", "간이스프링클러설비", S_SITE, .and (A 0 .ge 300) (A 0 .lt 600),
   "가)에 해당하지 않는 노유자 시설로 해당 시설로 사용하는 바닥면적의 합계가 300㎡ 이상 600㎡ 미만인 시설"⟩
def simple5da : IRow :=
  ⟨"별표4 1.마.5)다)", "간이스프링클러설비", S_SITE, .and (A 0 .lt 300) (.flag 0),
   "가)에 해당하지 않는 노유자 시설로 해당 시설로 사용하는 바닥면적의 합계가 300㎡ 미만이고, 창살"⟩
theorem elderly_noOverlap : checkAll (conds [sp5ra, simple5na, simple5da]) atMostOne = true := by decide +kernel
theorem elderly_withBars : checkAll (conds [sp5ra, simple5na, { simple5da with cond := A 0 .lt 300 }]) exactlyOne = true := by
  decide +kernel

def sp5ba : IRow := ⟨"별표4 1.라.5)바)", "스프링클러설비", S_ALL, A 0 .ge 600, "숙박시설"⟩
def simple6 : IRow :=
  ⟨"별표4 1.마.6)", "간이스프링클러설비", S_SITE, .and (A 0 .ge 300) (A 0 .lt 600),
   "숙박시설로 사용되는 바닥면적의 합계가 300㎡ 이상 600㎡ 미만인 시설"⟩
theorem lodging_steps : checkAll (conds [sp5ba, simple6]) atMostOne = true := by decide +kernel

/-! ## 묶음 5. 스프링클러 7)과 10)다) — 범위 역전
잣대 0 = 지하층·무창층 또는 층수가 4층 이상인 층 가운데 가장 넓은 층의 바닥면적(㎡).
입력 칸 0 = 공장 또는 창고시설, 입력 칸 1 = 지붕 또는 외벽이 불연재료가 아니거나 내화구조가 아님. -/

def sp7 : IRow :=
  ⟨"별표4 1.라.7)", "스프링클러설비", S_FLOOR, A 0 .ge 1000,
   "특정소방대상물의 지하층ㆍ무창층(축사는 제외한다) 또는 층수가 4층 이상인 층으로서 바닥면적이 1천㎡ 이상인 층이 있는 경우에는 해당 층"⟩
def sp10da : IRow :=
  ⟨"별표4 1.라.10)다)", "스프링클러설비", S_ALL,
   .and (.and (.flag 0) (.flag 1)) (.and (.not (A 0 .ge 1000)) (A 0 .ge 500)),
   "공장 또는 창고시설 중 7)에 해당하지 않는 것으로서 지하층ㆍ무창층 또는 층수가 4층 이상인 층 중 바닥면적이 500㎡ 이상인 경우에는 모든 층"⟩

/-- 「모든 층」 칸이 걸리는가. -/
def allFloors (e : Env) : Bool := sp10da.cond.eval e
/-- 「해당 층」 칸만 걸리는가. -/
def onlyThatFloor (e : Env) : Bool := sp7.cond.eval e && !(sp10da.cond.eval e)

/-- 반례 둘: 같은 공장(지붕·외벽 조건 참)에서 가장 넓은 지하층이 600㎡면 「모든 층」, 1,200㎡면 「해당 층」만. -/
theorem sprinklerScope_inversion :
    allFloors ⟨[600], [true, true]⟩ = true ∧ allFloors ⟨[1200], [true, true]⟩ = false ∧
      onlyThatFloor ⟨[1200], [true, true]⟩ = true := by decide +kernel

/-! ## 묶음 6. 연면적 2천·400 — 단독경보형 감지기 ↔ 자동화재탐지설비
잣대 0 = 연면적(㎡). -/

def single1 : IRow :=
  ⟨"별표4 2.가.1)", "단독경보형 감지기", S_SITE, A 0 .lt 2000, "교육연구시설 내에 있는 기숙사 또는 합숙소로서 연면적 2천㎡ 미만인 것"⟩
def detector5 : IRow :=
  ⟨"별표4 2.다.5)", "자동화재탐지설비", S_ALL, A 0 .ge 2000,
   "교육연구시설(교육시설 내에 있는 기숙사 및 합숙소를 포함한다) … 연면적 2천㎡ 이상인 경우에는 모든 층"⟩
theorem dorm_pair : checkAll (conds [single1, detector5]) exactlyOne = true := by decide +kernel

def single4 : IRow := ⟨"별표4 2.가.4)", "단독경보형 감지기", S_SITE, A 0 .lt 400, "연면적 400㎡ 미만의 유치원"⟩
def detector7 : IRow :=
  ⟨"별표4 2.다.7)", "자동화재탐지설비", S_ALL, A 0 .ge 400, "6)에 해당하지 않는 노유자 시설로서 연면적 400㎡ 이상인 노유자 시설"⟩
theorem kinder_pair : checkAll (conds [single4, detector7]) exactlyOne = true := by decide +kernel

/-! ## 묶음 7. 기계장치 주차 20대 — 물분무등 ↔ 연결살수
잣대 0 = 주차할 수 있는 차량 대수. 입력 칸 0 = 지붕과 외벽이 있음. -/

def waterSpray4 : IRow :=
  ⟨"별표4 1.바.4)", "물분무등소화설비", S_SITE, A 0 .ge 20, "기계장치에 의한 주차시설을 이용하여 20대 이상의 차량을 주차할 수 있는 시설"⟩
def sprinklerConn6 : IRow :=
  ⟨"별표4 5.다.6)", "연결살수설비", S_SITE, .and (A 0 .lt 20) (.flag 0),
   "기계장치에 의한 주차시설을 이용하여 20대 미만의 차량을 주차할 수 있는 시설(지붕과 외벽이 있는 경우만 해당한다)"⟩
theorem mechParking_noOverlap : checkAll (conds [waterSpray4, sprinklerConn6]) atMostOne = true := by decide +kernel
theorem mechParking_withRoof : checkAll (conds [waterSpray4, { sprinklerConn6 with cond := A 0 .lt 20 }]) exactlyOne = true := by
  decide +kernel

/-- 이 모듈의 칸 전부(숫자 대조·발췌 대조 도구가 읽는다). -/
def rows : List IRow :=
  [alarmEmergency5, detector15, single6, waterSpray3, sprinklerConn5, sprinklerConn2, sprinkler5ga, simple2da, sp5na, simple3na,
   simple3da, sp5ra, simple5na, simple5da, sp5ba, simple6, sp7, sp10da, single1, detector5, single4, detector7, waterSpray4,
   sprinklerConn6]

end BldFire.Fire
