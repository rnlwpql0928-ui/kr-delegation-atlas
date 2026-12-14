/-
@source law_id=001561 mst=276123 ef_yd=20260102 article=26 block_sha256=3f6b091f24397cd985c40642ae1fcce6096b6702454632b0bf001405a4b4450e
상속세 및 증여세법 제26조 상속세 세율표
node: KR:act:001561:20260102#26-0
원문: 법제처 get_article 응답 src/lawgokr/017_art_상증세법_26.json (sha256 2f70b1eb0195ac68ae963889ab97ac2540548a323e61660da7fdc1afc1c5c719)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.InheritTax26
open TaxCus

/-- 원문 줄 0: 「1억원 이하」 「과세표준의 100분의 10」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 100000000, hiIncl := true, base := 0, rate := ⟨10, 100⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「1억원 초과 5억원 이하」 「1천만원 + (1억원을 초과하는 금액의 100분의 20)」 -/
def r1 : Bracket :=
  { lo := 100000000, loIncl := false, hi := some 500000000, hiIncl := true, base := 10000000, rate := ⟨20, 100⟩, anchor := 100000000, anchorStated := true }

/-- 원문 줄 2: 「5억원 초과 10억원 이하」 「9천만원 + (5억원을 초과하는 금액의 100분의 30)」 -/
def r2 : Bracket :=
  { lo := 500000000, loIncl := false, hi := some 1000000000, hiIncl := true, base := 90000000, rate := ⟨30, 100⟩, anchor := 500000000, anchorStated := true }

/-- 원문 줄 3: 「10억원 초과 30억원 이하」 「2억4천만원 + (10억원을 초과하는 금액의 100분의 40)」 -/
def r3 : Bracket :=
  { lo := 1000000000, loIncl := false, hi := some 3000000000, hiIncl := true, base := 240000000, rate := ⟨40, 100⟩, anchor := 1000000000, anchorStated := true }

/-- 원문 줄 4: 「30억원 초과」 「10억4천만원 + (30억원을 초과하는 금액의 100분의 50)」 -/
def r4 : Bracket :=
  { lo := 3000000000, loIncl := false, hi := none, hiIncl := true, base := 1040000000, rate := ⟨50, 100⟩, anchor := 3000000000, anchorStated := true }

def rows : List Bracket := [r0, r1, r2, r3, r4]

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

end TaxCus.Tables.InheritTax26
