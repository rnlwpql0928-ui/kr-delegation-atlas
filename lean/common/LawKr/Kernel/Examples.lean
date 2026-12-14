import LawKr.Kernel.Basic
import LawKr.Kernel.Fault
import LawKr.Kernel.Norm

/-!
# 핵심 시험

손으로 쓴 작은 법령 두 개로 핵심 정의가 참·거짓을 바르게 가르는지 커널로 확인한다. 생성 모듈과 상관없다.
값은 실제 법령이 아니라 시험용이다.
-/

namespace LawKr.KernelTest
open LawKr

/-- 항 둘, 제1항에 호 둘. 제2항제3호는 없음. -/
noncomputable def a1 : Sec := ⟨"KR:act:000001:20260101#1", "1", .inForce,
  [("1", .inForce), ("1/1", .inForce), ("1/2", .inForce), ("2", .inForce)]⟩
/-- 삭제된 조. -/
noncomputable def a2 : Sec := ⟨"KR:act:000001:20260101#2", "2", .deleted, []⟩
/-- 항 없는 조에 호 셋, 제2호 삭제. -/
noncomputable def a3 : Sec := ⟨"KR:act:000001:20260101#3", "3", .inForce,
  [("0/1", .inForce), ("0/2", .deleted), ("0/3", .inForce)]⟩
/-- 같은 항 표시 둘, 제3항 건너뜀. -/
noncomputable def a5 : Sec := ⟨"KR:act:000001:20260101#5", "5", .inForce,
  [("1", .inForce), ("2", .inForce), ("2", .inForce), ("4", .inForce)]⟩

noncomputable def law1 : Law := ⟨"KR:act:000001:20260101", ["1", "2", "3", "5"]⟩
noncomputable def sub1 : Law := ⟨"KR:decree:000002:20260101", ["1", "2"]⟩

theorem law1_matches : law1.matches [a1, a2, a3, a5] = true := by decide +kernel

-- 건전한 참조: 제3조제1호 → 제1조제1항제2호
noncomputable def goodRefs : List Ref := [
  ⟨⟨a3, "0/1", some 0⟩, ⟨a1, "1/2", some 2⟩, .internal⟩,
  ⟨⟨a1, "2", some 3⟩, ⟨a3, "", none⟩, .internal⟩]

theorem goodRefs_ok : goodRefs.all Ref.ok = true := by decide +kernel

-- 삭제된 조, 삭제된 호, 위치가 틀린 자리는 건전하지 않다
example : (Ref.ok ⟨⟨a1, "1", some 0⟩, ⟨a2, "", none⟩, .internal⟩) = false := by decide +kernel
example : (Ref.ok ⟨⟨a1, "1", some 0⟩, ⟨a3, "0/2", some 1⟩, .internal⟩) = false := by decide +kernel
example : (Ref.ok ⟨⟨a1, "1", some 0⟩, ⟨a1, "1/2", some 1⟩, .internal⟩) = false := by decide +kernel

noncomputable def faults : List Fault := [
  ⟨"t1", .danglingRef, ⟨a1, "2", some 3⟩, "제1조제2항제3호", .missing a1 "2/3", ""⟩,
  ⟨"t2", .danglingRef, ⟨a1, "1", some 0⟩, "제9조", .noArticle law1 "9", ""⟩,
  ⟨"t3", .refToInactive, ⟨a1, "1", some 0⟩, "제2조", .inactive a2 "", ""⟩,
  ⟨"t4", .refToInactive, ⟨a1, "1", some 0⟩, "제3조제2호", .inactive a3 "0/2", ""⟩,
  ⟨"t5", .wrongLevel, ⟨a1, "1", some 0⟩, "제3조제1항", .levelSlip a3 "1" "0/1", ""⟩,
  ⟨"t6", .duplicateDesignation, ⟨a5, "", none⟩, "②", .duplicate a5 "2", ""⟩,
  ⟨"t7", .designationGap, ⟨a5, "", none⟩, "④", .gap a5 "2" "3" "4", ""⟩,
  ⟨"t8", .designationGap, ⟨a5, "", none⟩, "제5조", .artGap law1 "3" "4" "5", ""⟩,
  ⟨"t9", .delegationGap, ⟨a1, "1", some 0⟩, "대통령령으로 정한다", .noImpl sub1 ["3"] "1", ""⟩,
  ⟨"t10", .figureSlip, ⟨a1, "1", some 0⟩, "3명(두 명)", .figures 3 2, ""⟩,
  ⟨"t11", .expired, ⟨a1, "1", some 0⟩, "2020년 12월 31일까지", .pastDate 20201231 20261210, ""⟩,
  ⟨"t12", .staleName, ⟨a1, "1", some 0⟩, "안전행정부장관", .oldName "안전행정부" "부령 이름 목록", ""⟩]

theorem faults_ok : faults.all Fault.ok = true := by decide +kernel

-- 「다음 각 호」인데 호가 없음: 제1조제2항 아래에는 자리가 없다(제1조제1항 아래에는 있다)
example : (Fault.ok ⟨"t13", .missingList, ⟨a1, "2", some 3⟩, "다음 각 호", .noChildren a1 "2", ""⟩) = true := by decide +kernel
example : (Fault.ok ⟨"f8", .missingList, ⟨a1, "1", some 0⟩, "다음 각 호", .noChildren a1 "1", ""⟩) = false := by decide +kernel

-- 위임 근거: 하위 법령이 「대통령령으로 정하는」을 옮겼는데 상위 조 글의 위임 위계에 대통령령이 없음(총리령만 있음)
example : (Fault.ok ⟨"t14", .basisGap, ⟨a1, "1", some 0⟩, "법 제1조에서 대통령령으로 정하는", .noDelegWord "대통령령" ["총리령"], ""⟩) = true := by decide +kernel
example : (Fault.ok ⟨"f9", .basisGap, ⟨a1, "1", some 0⟩, "", .noDelegWord "대통령령" ["총리령", "대통령령"], ""⟩) = false := by decide +kernel
example : (Fault.ok ⟨"f10", .delegationGap, ⟨a1, "1", some 0⟩, "", .noDelegWord "대통령령" [], ""⟩) = false := by decide +kernel

-- 거짓 결함은 확인되지 않는다
example : (Fault.ok ⟨"f1", .danglingRef, ⟨a1, "1", some 0⟩, "", .missing a1 "1/2", ""⟩) = false := by decide +kernel
example : (Fault.ok ⟨"f2", .danglingRef, ⟨a1, "1", some 0⟩, "", .noArticle law1 "5", ""⟩) = false := by decide +kernel
example : (Fault.ok ⟨"f3", .designationGap, ⟨a1, "1", some 0⟩, "", .gap a1 "1" "2" "3", ""⟩) = false := by decide +kernel
example : (Fault.ok ⟨"f4", .delegationGap, ⟨a1, "1", some 0⟩, "", .noImpl sub1 ["1"] "1", ""⟩) = false := by decide +kernel
example : (Fault.ok ⟨"f5", .expired, ⟨a1, "1", some 0⟩, "", .pastDate 20271231 20261210, ""⟩) = false := by decide +kernel
-- 종류와 증거 꼴이 어긋나면 확인되지 않는다
example : (Fault.ok ⟨"f6", .expired, ⟨a1, "2", some 3⟩, "", .missing a1 "2/3", ""⟩) = false := by decide +kernel
-- 결함 자리가 없으면 확인되지 않는다
example : (Fault.ok ⟨"f7", .danglingRef, ⟨a1, "9", some 0⟩, "", .missing a1 "2/3", ""⟩) = false := by decide +kernel

-- 규칙 덮기: 제1조의 글 있는 자리(항 둘, 호 둘)마다 항목
noncomputable def cov1 : Coverage := ⟨a1, [
  ⟨⟨a1, "1", some 0⟩, [⟨.duty, "시험 주체", "시험 내용", [], [], "", "", "", [⟨a3, "", none⟩], "인용"⟩], true⟩,
  ⟨⟨a1, "1/1", some 1⟩, [], true⟩,
  ⟨⟨a1, "1/2", some 2⟩, [], true⟩,
  ⟨⟨a1, "2", some 3⟩, [⟨.permission, "시험 주체", "시험 내용", [], [], "", "", "", [], "인용"⟩], true⟩],
  [some 0, some 1, some 2, some 3]⟩

theorem cov1_ok : cov1.ok = true := by decide +kernel
theorem cov1_complete : cov1.complete = true := by decide +kernel
-- 자리 하나가 빠지면 완전하지 않다
example : (Coverage.complete ⟨a1, [⟨⟨a1, "1", some 0⟩, [], true⟩], [some 0, some 1]⟩) = false := by decide +kernel

end LawKr.KernelTest
