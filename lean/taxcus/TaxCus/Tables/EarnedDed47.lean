/-
@source law_id=001565 mst=280405 ef_yd=20260701 article=47 block_sha256=8a95db99881b1a5f992439b3a45b94b11ae233ff7104ced35a06eb9943dceb77
소득세법 제47조제1항 근로소득공제표
node: KR:act:001565:20260701#47-1
원문: 법제처 get_article 응답 src/lawgokr/023_art_소득세법_47.json (sha256 37c2b09104dc0c87dfc14caf75b141b646938ea1d8e94f569ba00aa8dda6056a)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.EarnedDed47
open TaxCus

/-- 원문 줄 0: 「500만원 이하」 「총 급여액의 100분의 70」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 5000000, hiIncl := true, base := 0, rate := ⟨70, 100⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「500만원 초과 1천 500만원 이하」 「350만원＋(500만원을 초과하는 금액의 100분의 40)」 -/
def r1 : Bracket :=
  { lo := 5000000, loIncl := false, hi := some 15000000, hiIncl := true, base := 3500000, rate := ⟨40, 100⟩, anchor := 5000000, anchorStated := true }

/-- 원문 줄 2: 「1천 500만원 초과 4천 500만원 이하」 「750만원＋(1천 500만원을 초과하는 금액의 100분의 15)」 -/
def r2 : Bracket :=
  { lo := 15000000, loIncl := false, hi := some 45000000, hiIncl := true, base := 7500000, rate := ⟨15, 100⟩, anchor := 15000000, anchorStated := true }

/-- 원문 줄 3: 「4천 500만원 초과 1억원 이하」 「1천 200만원＋(4천 500만원을 초과하는 금액의 100분의 5)」 -/
def r3 : Bracket :=
  { lo := 45000000, loIncl := false, hi := some 100000000, hiIncl := true, base := 12000000, rate := ⟨5, 100⟩, anchor := 45000000, anchorStated := true }

/-- 원문 줄 4: 「1억원 초과」 「1천 475만원＋(1억원을 초과하는 금액의 100분의 2)」 -/
def r4 : Bracket :=
  { lo := 100000000, loIncl := false, hi := none, hiIncl := true, base := 14750000, rate := ⟨2, 100⟩, anchor := 100000000, anchorStated := true }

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
theorem rates_mono : ratesMono rows = false := by decide +kernel

end TaxCus.Tables.EarnedDed47
