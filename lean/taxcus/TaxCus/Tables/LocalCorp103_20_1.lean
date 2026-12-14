/-
@source law_id=001649 mst=282559 ef_yd=20260701 article=103_20 block_sha256=d36c4ab5901c6dfa338a8c021be1d78ecd9437d13455ed158f382773cf7547fb
지방세법 제103조의20제1항제1호 법인지방소득세 표준세율표
node: KR:act:001649:20260701#103_20-1-1
원문: 법제처 get_article 응답 src/lawgokr/021_art_지방세법_103의20.json (sha256 9e542042d46b7fc52b448edf4ee72bd65971263e19e8b663e993cf7bdcd86585)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.LocalCorp103_20_1
open TaxCus

/-- 원문 줄 0: 「2억원 이하」 「과세표준의 1천분의 10」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 200000000, hiIncl := true, base := 0, rate := ⟨10, 1000⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「2억원 초과 200억원 이하」 「200만원 + (2억원을 초과하는 금액의 1천분의 20)」 -/
def r1 : Bracket :=
  { lo := 200000000, loIncl := false, hi := some 20000000000, hiIncl := true, base := 2000000, rate := ⟨20, 1000⟩, anchor := 200000000, anchorStated := true }

/-- 원문 줄 2: 「200억원 초과 3천억원 이하」 「3억9천800만원 + (200억원을 초과하는 금액의 1천분의 22)」 -/
def r2 : Bracket :=
  { lo := 20000000000, loIncl := false, hi := some 300000000000, hiIncl := true, base := 398000000, rate := ⟨22, 1000⟩, anchor := 20000000000, anchorStated := true }

/-- 원문 줄 3: 「3천억원 초과」 「65억5천800만원 + (3천억원을 초과하는 금액의 1천분의 25)」 -/
def r3 : Bracket :=
  { lo := 300000000000, loIncl := false, hi := none, hiIncl := true, base := 6558000000, rate := ⟨25, 1000⟩, anchor := 300000000000, anchorStated := true }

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

end TaxCus.Tables.LocalCorp103_20_1
