import Housing.Core.Bracket

/-!
# 공동주택관리법 제36조③ · 시행령 제36조① · 시행령 별표 4 — 담보책임기간

@source doc=공동주택관리법 제36조 file=kr/공동주택관리법/법률.md via=legalize-kr(법제처 원문 사본) fetched=2026-12-11T00:45+09:00
@source doc=공동주택관리법 시행령 제36조 file=kr/공동주택관리법/시행령.md via=legalize-kr fetched=2026-12-11T00:45+09:00
@source doc=공동주택관리법 시행령 별표4 mst=287261 ef_yd=20260701 id=KR:decree:012644:20260701#byeolpyo-4 via=get_attached_form(mst=287261,ef_yd=20260701,no=4) file=domains/housing/sources/aptdecree_287261_byeolpyo4.json fetched=2026-12-11T00:57:37+09:00

원문 발췌:
- 법 제36조③: 「… 공동주택의 내력구조부별 및 시설공사별로 10년의 범위에서 대통령령으로 정한다.」
- 영 제36조①1: 「내력구조부별 … 하자에 대한 담보책임기간: 10년」, ①2: 「시설공사별 하자에 대한 담보책임기간: 별표 4에 따른 기간」
- 별표 4(시설공사 1.~21., 기간 칸은 묶음 칸): 1. 마감공사 「2년」 · 2. 옥외급수ㆍ위생 관련 ~ 15. 잡공사 「3년」 · 16. 대지조성공사 ~ 21. 방수공사 「5년」
- 별표 4 비고: 「… 지반공사의 경우 담보책임기간은 10년」

묶음 칸 읽기(제1호만 2년, 제2호~제15호 3년, 제16호~제21호 5년)는 법제처 응답의 표 그림에서 읽은 것이다. 원문 PDF와는 맞대지 않았다.

이 모듈이 증명하는 것:
1. 기간 묶음 셋이 시설공사 번호 1~21을 빈틈·겹침 없이 나눈다(「그 밖」 칸 22 이상을 덧붙여, `bands_tile`).
2. 영 제36조①1의 10년, 별표 4의 모든 기간, 비고의 10년이 법 제36조③의 「10년의 범위」 안이다(`all_within_act`).
-/

namespace Housing.Management

open Housing

/-- 법 제36조③ 「10년의 범위」. -/
def actCapYears : Nat := 10
/-- 영 제36조①1 내력구조부 10년. -/
def structuralYears : Nat := 10
/-- 별표 4 비고 지반공사 10년. -/
def groundYears : Nat := 10

/-- 별표 4 기간 묶음: 시설공사 번호 칸(원문 「1.」~「21.」의 번호)과 기간(년). 마지막 칸은 「그 밖」(22 이상, 기간 없음). -/
def bands : List (Cond × Option Nat) :=
  [ ([(.ge, 1), (.lt, 2)], some 2),
    ([(.ge, 2), (.lt, 16)], some 3),
    ([(.ge, 16), (.lt, 22)], some 5),
    ([(.ge, 22)], none) ]

/-- 1. 번호 1부터 빈틈·겹침 없음. -/
theorem bands_tile : Cond.tilesFrom 1 (bands.map Prod.fst) = true := by decide

/-- 2. 모든 기간이 법의 범위 안. -/
theorem all_within_act :
    structuralYears ≤ actCapYears ∧ groundYears ≤ actCapYears ∧
    (bands.filterMap Prod.snd).all (fun y => decide (y ≤ actCapYears)) = true := by decide

end Housing.Management
