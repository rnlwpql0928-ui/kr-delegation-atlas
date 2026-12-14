import Housing.Core.Bracket

/-!
# 주택공급에 관한 규칙 별표 1 — 가점제 적용기준 제2호나목(가점 산정기준)

@source doc=주택공급에 관한 규칙 별표1 mst=292055 ef_yd=20261124 id=KR:rule:008243:20261124#byeolpyo-1 via=get_attached_form(mst=292055,ef_yd=20261124,no=1) file=domains/housing/sources/supply_292055_byeolpyo1.json fetched=2026-12-11T00:57:36+09:00

원문 표(가점항목 · 가점상한 · 가점구분 · 점수):
- ① 무주택기간, 상한 32: 1년 미만 2 · 1년 이상～2년 미만 4 · … · 14년 이상～15년 미만 30 · 15년 이상 32
- ② 부양가족수, 상한 35: 0명 5 · 1명 10 · 2명 15 · 3명 20 · 4명 25 · 5명 30 · 6명이상 35
- ③ 주택청약종합저축 가입기간, 상한 17: 6개월 미만 1 · 6개월 이상～1년 미만 2 · 1년 이상～2년 미만 3 · … · 14년 이상～15년 미만 16 · 15년 이상 17
- 비고 2: 「… 합산한 점수가 17점을 초과하는 경우에는 17점으로 한다.」

옮긴 꼴: 기간은 개월 수(1년 = 12개월)로, 「N명」은 「N 이상 N 이하」로 옮겼다(원문은 「N명」·「6명이상」).

이 모듈이 증명하는 것:
1. 세 항목의 칸이 각각 0부터 모든 값을 빈틈·겹침 없이 나눈다(`*_tiles`).
2. 칸 순서대로 점수가 늘어난다(`*_increasing`). 그래서 기간·인원이 늘 때 점수는 줄지 않는다.
3. 각 항목의 마지막 칸 점수가 그 항목의 「가점상한」 칸 수와 같다(`*_top_eq_cap`).
4. 비고 2의 합산 상한 「17점」이 ③의 가점상한 17과 같다(`note2_eq_cap3`).
-/

namespace Housing.Supply

open Housing

/-- 표의 한 칸: 구분(원문 비교말 그대로) · 점수. -/
abbrev PRow := Cond × Nat

/-- ① 무주택기간(개월). -/
def homeless : List PRow :=
  [ ([(.lt, 12)], 2) ] ++
  (List.range 14).map (fun k => ([(.ge, 12 * (k + 1)), (.lt, 12 * (k + 2))], 2 * (k + 2))) ++
  [ ([(.ge, 180)], 32) ]

/-- ①의 가점상한 칸. -/
def cap1 : Nat := 32

/-- ② 부양가족수(명). -/
def dependents : List PRow :=
  (List.range 6).map (fun k => ([(.ge, k), (.le, k)], 5 * (k + 1))) ++ [ ([(.ge, 6)], 35) ]

/-- ②의 가점상한 칸. -/
def cap2 : Nat := 35

/-- ③ 주택청약종합저축 가입기간(개월). -/
def account : List PRow :=
  [ ([(.lt, 6)], 1), ([(.ge, 6), (.lt, 12)], 2) ] ++
  (List.range 14).map (fun k => ([(.ge, 12 * (k + 1)), (.lt, 12 * (k + 2))], k + 3)) ++
  [ ([(.ge, 180)], 17) ]

/-- ③의 가점상한 칸. -/
def cap3 : Nat := 17

/-- 비고 2의 합산 상한 「17점」(③과 따로 적은 수). -/
def note2Cap : Nat := 17

/-- 원문 점수 칸을 그대로 적은 목록(위 식으로 만든 칸과 맞대기용). -/
def homelessText : List Nat := [2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 28, 30, 32]
def dependentsText : List Nat := [5, 10, 15, 20, 25, 30, 35]
def accountText : List Nat := [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17]

/-- 식으로 만든 칸의 점수가 원문 점수 칸과 하나씩 같다. -/
theorem scores_match_text :
    homeless.map Prod.snd = homelessText ∧ dependents.map Prod.snd = dependentsText ∧
    account.map Prod.snd = accountText := by decide

/-- 1. 빈틈·겹침 없음. -/
theorem homeless_tiles : Cond.tiles (homeless.map Prod.fst) = true := by decide
theorem dependents_tiles : Cond.tiles (dependents.map Prod.fst) = true := by decide
theorem account_tiles : Cond.tiles (account.map Prod.fst) = true := by decide

/-- 뒤 칸 점수가 앞 칸보다 크다. -/
def increasing : List Nat → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest => decide (a < b) && increasing (b :: rest)

/-- 2. 칸 순서대로 점수가 늘어난다. -/
theorem homeless_increasing : increasing (homeless.map Prod.snd) = true := by decide
theorem dependents_increasing : increasing (dependents.map Prod.snd) = true := by decide
theorem account_increasing : increasing (account.map Prod.snd) = true := by decide

/-- 3. 마지막 칸 점수 = 가점상한. -/
theorem homeless_top_eq_cap : (homeless.getLast?.map Prod.snd) = some cap1 := by decide
theorem dependents_top_eq_cap : (dependents.getLast?.map Prod.snd) = some cap2 := by decide
theorem account_top_eq_cap : (account.getLast?.map Prod.snd) = some cap3 := by decide

/-- 4. 비고 2의 17점 = ③ 가점상한. -/
theorem note2_eq_cap3 : note2Cap = cap3 := by decide

/-- 셋을 더한 가점 최댓값(원문에 적힌 수가 아니라 표에서 계산한 값). -/
theorem max_total : cap1 + cap2 + cap3 = 84 := by decide

end Housing.Supply
