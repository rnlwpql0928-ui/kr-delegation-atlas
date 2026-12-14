import LawKr.Kernel.Basic

/-!
# 결함 — 갈래와 종류, 아는 방법

꼴은 `lexifina/lean-us-law`(CC0-1.0)의 `UsLaw/Kernel/Fault.lean`을 따른다. 결함마다 종류가 있고, 종류는 다섯
갈래 가운데 하나에 든다. 갈래는 읽는 사람이 결함에 던지는 질문 하나에 답한다.

* 참조(`reference`): 인용이 가야 할 곳으로 가는가? 없는 조문·자리를 가리킴(`danglingRef`), 삭제된 조문·자리를
  가리킴(`refToInactive`), 있는 자리지만 단계 말이 틀림(「제5조제2항」인데 그 조에는 항이 없고 제2호가 있음,
  `wrongLevel`), 위임했는데 하위 법령 글 어디에도 그 조를 받는 자리가 없음(`delegationGap`), 하위 법령이 상위 조를
  위임 근거로 들며 「대통령령으로 정하는」 같은 말을 옮겼는데 그 상위 조 글에 그 위계로 정하라는 말이 없음(`basisGap`).
* 번호(`numbering`): 법령 자신의 번호가 바른가? 같은 표시 둘(`duplicateDesignation`), 건너뛴 표시(`designationGap`).
* 문구(`wording`): 숫자와 그 숫자를 풀어 쓴 말이 다름(`figureSlip`), 「다음 각 호」라고 예고했는데 그 아래 호가 없음(`missingList`).
* 논리(`logic`): 이번 실행에서는 만들지 않는다(읽기로만 나오는 갈래).
* 낡음(`outdated`): 지난 날짜를 살아 있는 기한처럼 적음(`expired`), 없어진 기관·법률 이름(`staleName`).

결함을 아는 방법은 종류가 아니라 증거(`Evidence`)가 정한다.
* 증명(`proof`): 증거가 생성된 구조(조 목록·자리 목록)이고, 커널이 `decide`로 결함 자체를 확인한다.
* 기계(`machine`): 결정적인 프로그램이 글에서 읽어 낸 값(하위 법령의 상위법 인용 목록, 글의 날짜·숫자, 이름표)이
  증거다. 커널은 그 값에 대한 조건(목록에 없음, 날짜가 기준일보다 앞섬, 두 수가 다름)만 확인하고, 값을 옳게
  읽었는지는 인용한 글로 사람이 확인한다.
-/

namespace LawKr

inductive Family where
  | reference | numbering | wording | logic | outdated
  deriving DecidableEq, Repr, Inhabited

inductive FaultKind where
  | danglingRef | refToInactive | wrongLevel | delegationGap | basisGap
  | duplicateDesignation | designationGap
  | figureSlip | missingList
  | expired | staleName
  deriving DecidableEq, Repr, Inhabited

def FaultKind.family : FaultKind → Family
  | .danglingRef | .refToInactive | .wrongLevel | .delegationGap | .basisGap => .reference
  | .duplicateDesignation | .designationGap => .numbering
  | .figureSlip | .missingList => .wording
  | .expired | .staleName => .outdated

inductive Method where
  | proof | machine
  deriving DecidableEq, Repr, Inhabited

inductive Evidence where
  /-- 인용한 조에 그 항·호·목 자리가 없다 -/
  | missing (s : Sec) (path : String)
  /-- 인용한 법령에 그 조가 없다 -/
  | noArticle (l : Law) (key : String)
  /-- 인용한 자리가 있지만 시행 중이 아니다(삭제 등) -/
  | inactive (s : Sec) (path : String)
  /-- 글이 말한 단계의 자리(`said`)는 없고, 같은 표시가 다른 단계(`fits`)에 있다 -/
  | levelSlip (s : Sec) (said fits : String)
  /-- 한 조 안에 같은 표시 경로가 둘 이상 -/
  | duplicate (s : Sec) (path : String)
  /-- 한 법령 안에 같은 조 이름이 둘 이상 -/
  | dupArticle (l : Law) (key : String)
  /-- 한 조 안에서 `before`와 `after`가 있고 그 사이의 `skipped`가 없다(생성기가 이웃한 표시만 고른다) -/
  | gap (s : Sec) (before skipped after : String)
  /-- 한 법령 안에서 조 `before`와 `after`가 있고 그 사이의 `skipped`가 없다 -/
  | artGap (l : Law) (before skipped after : String)
  /-- 하위 법령 `sub`(조가 하나 이상)의 글에서 읽은 상위 법령 조 인용 목록 `cites`에 위임한 조 `art`가 없다 -/
  | noImpl (sub : Law) (cites : List String) (art : String)
  /-- 조 `s`의 자리 `path`가 있고, 그 아래 자리(`path/`로 시작하는 경로)가 하나도 없다(「다음 각 호」라고 했는데 호가 없음) -/
  | noChildren (s : Sec) (path : String)
  /-- 글의 숫자 `digits`와 같은 글에서 그 숫자를 풀어 쓴 말의 값 `spelled`가 다르다 -/
  | figures (digits spelled : Nat)
  /-- 글이 기한으로 적은 날짜 `date`(YYYYMMDD)가 기준일 `asOf`보다 앞선다 -/
  | pastDate (date asOf : Nat)
  /-- 글이 지금 이름처럼 적은 `name`이 기준 목록(`source`)에서 없어진 이름이다 -/
  | oldName (name source : String)
  /-- 하위 법령 글이 상위 조의 위임 말로 옮긴 위계 `said`(예 「대통령령」)가, 그 상위 조 글에서 읽은 위임 위계 목록 `found`에 없다 -/
  | noDelegWord (said : String) (found : List String)
  deriving Repr, Inhabited

/-- 커널이 확인하는 것. 증명 꼴에서는 결함 자체이고, 기계 꼴에서는 읽어 낸 값에 대한 조건이다. -/
def Evidence.check : Evidence → Bool
  | .missing s p => !s.has p
  | .noArticle l k => l.lacks k
  | .inactive s p => s.has p && !s.live p
  | .levelSlip s a b => !s.has a && s.has b
  | .duplicate s p => decide (s.count p ≥ 2)
  | .dupArticle l k => decide ((l.arts.filter (· == k)).length ≥ 2)
  | .gap s a p b => s.has a && !s.has p && s.has b
  | .artGap l a p b => l.holds a && l.lacks p && l.holds b
  | .noImpl sub cs a => !sub.arts.isEmpty && !cs.contains a
  | .noChildren s p => s.has p && !(s.subs.any (fun x => x.1.startsWith (p ++ "/")))
  | .figures d w => d != w
  | .pastDate d t => decide (d < t)
  | .oldName n src => n != "" && src != ""
  | .noDelegWord w ws => w != "" && !ws.contains w

def Evidence.method : Evidence → Method
  | .missing _ _ | .noArticle _ _ | .inactive _ _ | .levelSlip _ _ _ | .duplicate _ _ | .dupArticle _ _
  | .gap _ _ _ _ | .artGap _ _ _ _ | .noChildren _ _ => .proof
  | .noImpl _ _ _ | .figures _ _ | .pastDate _ _ | .oldName _ _ | .noDelegWord _ _ => .machine

/-- 종류와 증거의 꼴이 맞는다. -/
def Evidence.fits (k : FaultKind) : Evidence → Bool
  | .missing _ _ | .noArticle _ _ => k == .danglingRef
  | .inactive _ _ => k == .refToInactive
  | .levelSlip _ _ _ => k == .wrongLevel
  | .duplicate _ _ | .dupArticle _ _ => k == .duplicateDesignation
  | .gap _ _ _ _ | .artGap _ _ _ _ => k == .designationGap
  | .noImpl _ _ _ => k == .delegationGap
  | .noChildren _ _ => k == .missingList
  | .figures _ _ => k == .figureSlip
  | .pastDate _ _ => k == .expired
  | .oldName _ _ => k == .staleName
  | .noDelegWord _ _ => k == .basisGap

structure Fault where
  /-- 안정된 id(종류·자리·대상·글의 해시) -/
  id : String
  kind : FaultKind
  /-- 결함 글이 있는 자리 -/
  site : Loc
  /-- 법제처 웹 화면 글 그대로의 인용 -/
  words : String
  evidence : Evidence
  /-- 읽는 사람을 위한 한 줄(결론 문장이 아니라 무엇을 확인했는지) -/
  note : String := ""
  deriving Repr, Inhabited

/-- 결함 자리가 있고, 종류와 증거 꼴이 맞고, 증거가 확인된다. -/
def Fault.ok (f : Fault) : Bool := f.site.valid && f.evidence.fits f.kind && f.evidence.check

def Fault.method (f : Fault) : Method := f.evidence.method

end LawKr
