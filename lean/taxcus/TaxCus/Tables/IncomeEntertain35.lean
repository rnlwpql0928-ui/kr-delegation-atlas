/-
@source law_id=001565 mst=280405 ef_yd=20260701 article=35 block_sha256=5c64e1b82d5e9aa3fd1980983224aaad831d8a1c6d1a1708a5f41d1479ae3fd6
소득세법 제35조제3항제2호 기업업무추진비 수입금액별 한도 비율표
node: KR:act:001565:20260701#35-3-2
원문: 법제처 get_article 응답 src/lawgokr/025_art_소득세법_35.json (sha256 175d6b2c804e864174bc51d40c41807624d189f7641fb7a75b54a44a80a5eb20)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.IncomeEntertain35
open TaxCus

/-- 원문 줄 0: 「가. 100억원 이하」 「1만분의 30」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 10000000000, hiIncl := true, base := 0, rate := ⟨30, 10000⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「나. 100억원 초과 500억원 이하」 「3천만원 ＋ [(수입금액 － 100억원) × 1만분의 20]」 -/
def r1 : Bracket :=
  { lo := 10000000000, loIncl := false, hi := some 50000000000, hiIncl := true, base := 30000000, rate := ⟨20, 10000⟩, anchor := 10000000000, anchorStated := true }

/-- 원문 줄 2: 「다. 500억원 초과」 「1억1천만원 ＋ [(수입금액 － 500억원) × 1만분의 3]」 -/
def r2 : Bracket :=
  { lo := 50000000000, loIncl := false, hi := none, hiIncl := true, base := 110000000, rate := ⟨3, 10000⟩, anchor := 50000000000, anchorStated := true }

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
theorem rates_mono : ratesMono rows = false := by decide +kernel

end TaxCus.Tables.IncomeEntertain35
