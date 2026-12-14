/-
@source law_id=001649 mst=282559 ef_yd=20260701 article=92 block_sha256=a8f0d59e67f41a2d01f2db6124ea289f6e4e0335cda605d053f3450a87bafee6
지방세법 제92조제1항 개인지방소득세 표준세율표
node: KR:act:001649:20260701#92-1
원문: 법제처 get_article 응답 src/lawgokr/020_art_지방세법_92.json (sha256 e5e6d0675ebd1228ba7a4d26fe237c25dfef812ad6149a539fd579f00eaadc51)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.LocalIncome92
open TaxCus

/-- 원문 줄 0: 「1천400만원 이하」 「과세표준의 1천분의 6」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 14000000, hiIncl := true, base := 0, rate := ⟨6, 1000⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「1천400만원 초과 5천만원 이하」 「8만4천원 + (1천400만원을 초과하는 금액의 1천분의 15)」 -/
def r1 : Bracket :=
  { lo := 14000000, loIncl := false, hi := some 50000000, hiIncl := true, base := 84000, rate := ⟨15, 1000⟩, anchor := 14000000, anchorStated := true }

/-- 원문 줄 2: 「5천만원 초과 8천800만원 이하」 「62만4천원 + (5천만원을 초과하는 금액의 1천분의 24)」 -/
def r2 : Bracket :=
  { lo := 50000000, loIncl := false, hi := some 88000000, hiIncl := true, base := 624000, rate := ⟨24, 1000⟩, anchor := 50000000, anchorStated := true }

/-- 원문 줄 3: 「8천800만원 초과 1억5천만원 이하」 「153만6천원 + (8천800만원을 초과하는 금액의 1천분의 35)」 -/
def r3 : Bracket :=
  { lo := 88000000, loIncl := false, hi := some 150000000, hiIncl := true, base := 1536000, rate := ⟨35, 1000⟩, anchor := 88000000, anchorStated := true }

/-- 원문 줄 4: 「1억5천만원 초과 3억원 이하」 「370만6천원 + (1억5천만원을 초과하는 금액의 1천분의 38)」 -/
def r4 : Bracket :=
  { lo := 150000000, loIncl := false, hi := some 300000000, hiIncl := true, base := 3706000, rate := ⟨38, 1000⟩, anchor := 150000000, anchorStated := true }

/-- 원문 줄 5: 「3억원 초과 5억원 이하」 「940만6천원 + (3억원을 초과하는 금액의 1천분의 40)」 -/
def r5 : Bracket :=
  { lo := 300000000, loIncl := false, hi := some 500000000, hiIncl := true, base := 9406000, rate := ⟨40, 1000⟩, anchor := 300000000, anchorStated := true }

/-- 원문 줄 6: 「5억원 초과 10억원 이하」 「1천740만6천원 + (5억원을 초과하는 금액의 1천분의 42)」 -/
def r6 : Bracket :=
  { lo := 500000000, loIncl := false, hi := some 1000000000, hiIncl := true, base := 17406000, rate := ⟨42, 1000⟩, anchor := 500000000, anchorStated := true }

/-- 원문 줄 7: 「10억원 초과」 「3천840만6천원 + (10억원을 초과하는 금액의 1천분의 45)」 -/
def r7 : Bracket :=
  { lo := 1000000000, loIncl := false, hi := none, hiIncl := true, base := 38406000, rate := ⟨45, 1000⟩, anchor := 1000000000, anchorStated := true }

def rows : List Bracket := [r0, r1, r2, r3, r4, r5, r6, r7]

/-- ①②③ 0에서 시작해 빈틈·겹침 없이 끝까지 가고, 경계마다 한쪽만 닫혔다. -/
theorem wf_ok : wf rows = true := by decide +kernel

/-- ①② 모든 금액(원)이 정확히 한 줄에 든다. -/
theorem exactlyOne (x : Nat) : ivCount (rows.map Bracket.iv) x = 1 :=
  wf_zero_exactlyOne wf_ok (by decide +kernel) x

/-- ④ 경계마다 앞 줄 식과 뒤 줄 식이 같은 세액을 준다. -/
theorem cont_ok : cont rows = true := by decide +kernel

/-- 세율 칸의 「○○원을 초과하는 금액」이 그 줄 아래 경계와 같다. -/
theorem anchors_ok : anchorsOk rows = true := by decide +kernel

/-- 세율이 줄마다 줄지 않는가(성질 기록, 후보 아님). -/
theorem rates_mono : ratesMono rows = true := by decide +kernel

end TaxCus.Tables.LocalIncome92
