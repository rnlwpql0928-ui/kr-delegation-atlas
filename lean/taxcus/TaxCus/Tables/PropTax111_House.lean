/-
@source law_id=001649 mst=282559 ef_yd=20260701 article=111 block_sha256=d6f80a6c918f909ac8259b3bf1fcf67327e408342c5ca48eb2373c1b85c81d85
지방세법 제111조제1항제3호나목 주택 재산세율표
node: KR:act:001649:20260701#111-1-3-2
원문: 법제처 get_article 응답 src/lawgokr/022_art_지방세법_111.json (sha256 561943faddea410976262689a2ad5c6dd9f334947810818a60f01b6e7a0c32d2)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.PropTax111_House
open TaxCus

/-- 원문 줄 0: 「6천만원 이하」 「1,000분의 1」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 60000000, hiIncl := true, base := 0, rate := ⟨1, 1000⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「6천만원 초과 1억5천만원 이하」 「60,000원＋6천만원 초과금액의 1,000분의 1.5」 -/
def r1 : Bracket :=
  { lo := 60000000, loIncl := false, hi := some 150000000, hiIncl := true, base := 60000, rate := ⟨15, 10000⟩, anchor := 60000000, anchorStated := true }

/-- 원문 줄 2: 「1억5천만원 초과 3억원 이하」 「195,000원＋1억5천만원 초과금액의 1,000분의 2.5」 -/
def r2 : Bracket :=
  { lo := 150000000, loIncl := false, hi := some 300000000, hiIncl := true, base := 195000, rate := ⟨25, 10000⟩, anchor := 150000000, anchorStated := true }

/-- 원문 줄 3: 「3억원 초과」 「570,000원＋3억원 초과금액의 1,000분의 4」 -/
def r3 : Bracket :=
  { lo := 300000000, loIncl := false, hi := none, hiIncl := true, base := 570000, rate := ⟨4, 1000⟩, anchor := 300000000, anchorStated := true }

def rows : List Bracket := [r0, r1, r2, r3]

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

end TaxCus.Tables.PropTax111_House
