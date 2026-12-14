/-
@source law_id=009873 mst=280417 ef_yd=20260101 article=9 block_sha256=5d043be1d704443761dea0a4259c82cdfff981771233bc67587917c85a5208bb
종합부동산세법 제9조제1항제2호 3주택 이상 세율표
node: KR:act:009873:20260101#9-1-2
원문: 법제처 get_article 응답 src/lawgokr/018_art_종부세법_9.json (sha256 d85461130e4350c4b1c1c07e6d25eacd6424c132aaa7ae7115340983f8b6f75c)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.CompRE9_2
open TaxCus

/-- 원문 줄 0: 「3억원 이하」 「1천분의 5」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 300000000, hiIncl := true, base := 0, rate := ⟨5, 1000⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「3억원 초과 6억원 이하」 「150만원+(3억원을 초과하는 금액의 1천분의 7)」 -/
def r1 : Bracket :=
  { lo := 300000000, loIncl := false, hi := some 600000000, hiIncl := true, base := 1500000, rate := ⟨7, 1000⟩, anchor := 300000000, anchorStated := true }

/-- 원문 줄 2: 「6억원 초과 12억원 이하」 「360만원+(6억원을 초과하는 금액의 1천분의 10)」 -/
def r2 : Bracket :=
  { lo := 600000000, loIncl := false, hi := some 1200000000, hiIncl := true, base := 3600000, rate := ⟨10, 1000⟩, anchor := 600000000, anchorStated := true }

/-- 원문 줄 3: 「12억원 초과 25억원 이하」 「960만원+(12억원을 초과하는 금액의 1천분의 20)」 -/
def r3 : Bracket :=
  { lo := 1200000000, loIncl := false, hi := some 2500000000, hiIncl := true, base := 9600000, rate := ⟨20, 1000⟩, anchor := 1200000000, anchorStated := true }

/-- 원문 줄 4: 「25억원 초과 50억원 이하」 「3천560만원+(25억원을 초과하는 금액의 1천분의 30)」 -/
def r4 : Bracket :=
  { lo := 2500000000, loIncl := false, hi := some 5000000000, hiIncl := true, base := 35600000, rate := ⟨30, 1000⟩, anchor := 2500000000, anchorStated := true }

/-- 원문 줄 5: 「50억원 초과 94억원 이하」 「1억1천60만원+(50억원을 초과하는 금액의 1천분의 40)」 -/
def r5 : Bracket :=
  { lo := 5000000000, loIncl := false, hi := some 9400000000, hiIncl := true, base := 110600000, rate := ⟨40, 1000⟩, anchor := 5000000000, anchorStated := true }

/-- 원문 줄 6: 「94억원 초과」 「2억8천660만원+(94억원을 초과하는 금액의 1천분의 50)」 -/
def r6 : Bracket :=
  { lo := 9400000000, loIncl := false, hi := none, hiIncl := true, base := 286600000, rate := ⟨50, 1000⟩, anchor := 9400000000, anchorStated := true }

def rows : List Bracket := [r0, r1, r2, r3, r4, r5, r6]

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

end TaxCus.Tables.CompRE9_2
