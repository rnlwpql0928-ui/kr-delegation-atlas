/-
@source law_id=009873 mst=280417 ef_yd=20260101 article=14 block_sha256=5f805512c2e36ba5c32d6357c4f1919cbb19f730d39ce0f69f54c705a1ef98a3
종합부동산세법 제14조제4항 별도합산과세대상 토지 세율표
node: KR:act:009873:20260101#14-4
원문: 법제처 get_article 응답 src/lawgokr/019_art_종부세법_14.json (sha256 d4c7abe8748f7e1c7b58b659c38fe9008904a33d9d8eb6be9595b98a44f39982)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.CompRE14_4
open TaxCus

/-- 원문 줄 0: 「200억원 이하」 「1천분의 5」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 20000000000, hiIncl := true, base := 0, rate := ⟨5, 1000⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「200억원 초과 400억원 이하」 「1억원+(200억원을 초과하는 금액의 1천분의 6)」 -/
def r1 : Bracket :=
  { lo := 20000000000, loIncl := false, hi := some 40000000000, hiIncl := true, base := 100000000, rate := ⟨6, 1000⟩, anchor := 20000000000, anchorStated := true }

/-- 원문 줄 2: 「400억원 초과」 「2억2천만원+(400억원을 초과하는 금액의 1천분의 7)」 -/
def r2 : Bracket :=
  { lo := 40000000000, loIncl := false, hi := none, hiIncl := true, base := 220000000, rate := ⟨7, 1000⟩, anchor := 40000000000, anchorStated := true }

def rows : List Bracket := [r0, r1, r2]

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

end TaxCus.Tables.CompRE14_4
