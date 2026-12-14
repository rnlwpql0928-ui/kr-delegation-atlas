/-
@source law_id=001563 mst=280349 ef_yd=20260701 article=55 block_sha256=17ceec9c3404f86622e3c88528ea78654d8ea0101e0e127ee53b27d1eec482c8
법인세법 제55조제1항제1호 내국법인 세율표
node: KR:act:001563:20260701#55-1-1
원문: 법제처 get_article 응답 src/lawgokr/016_art_법인세법_55.json (sha256 14e2f7bbc39d9e0c3dd0ff6e442de5345ffc9195f5c290476983e786c3c90144)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.CorpTax55_1
open TaxCus

/-- 원문 줄 0: 「2억원 이하」 「과세표준의 100분의 10」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 200000000, hiIncl := true, base := 0, rate := ⟨10, 100⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「2억원 초과 200억원 이하」 「2천만원 + (2억원을 초과하는 금액의 100분의 20)」 -/
def r1 : Bracket :=
  { lo := 200000000, loIncl := false, hi := some 20000000000, hiIncl := true, base := 20000000, rate := ⟨20, 100⟩, anchor := 200000000, anchorStated := true }

/-- 원문 줄 2: 「200억원 초과 3천억원 이하」 「39억8천만원 + (200억원을 초과하는 금액의 100분의 22)」 -/
def r2 : Bracket :=
  { lo := 20000000000, loIncl := false, hi := some 300000000000, hiIncl := true, base := 3980000000, rate := ⟨22, 100⟩, anchor := 20000000000, anchorStated := true }

/-- 원문 줄 3: 「3천억원 초과」 「655억8천만원 + (3천억원을 초과하는 금액의 100분의 25)」 -/
def r3 : Bracket :=
  { lo := 300000000000, loIncl := false, hi := none, hiIncl := true, base := 65580000000, rate := ⟨25, 100⟩, anchor := 300000000000, anchorStated := true }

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

end TaxCus.Tables.CorpTax55_1
