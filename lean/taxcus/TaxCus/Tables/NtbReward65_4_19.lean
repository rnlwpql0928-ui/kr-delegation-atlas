/-
@source law_id=002884 mst=283623 ef_yd=20260701 article=65_4 block_sha256=e0d0a36418cea48c1a0e078bbb0063452611bb1a12e59f57b8c94f63349afb6b
국세기본법 시행령 제65조의4제19항 현금영수증 미발급 신고 포상금표
node: KR:decree:002884:20260701#65_4-19
원문: 법제처 get_article 응답 src/lawgokr/027_art_국기법령_65의4.json (sha256 9ffd63b3dab1db2e1208fb0856fbf543f8ff43840594a5aef2609e2c10dc75e4)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.NtbReward65_4_19
open TaxCus

/-- 원문 줄 0: 「5만원 이하」 「1만원」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 50000, hiIncl := true, base := 10000, rate := ⟨0, 1⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「5만원 초과 125만원 이하」 「현금영수증을 발급하지 않은 금액의 100분의 20에 해당하는 금액」 -/
def r1 : Bracket :=
  { lo := 50000, loIncl := false, hi := some 1250000, hiIncl := true, base := 0, rate := ⟨20, 100⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 2: 「125만원 초과」 「25만원」 -/
def r2 : Bracket :=
  { lo := 1250000, loIncl := false, hi := none, hiIncl := true, base := 250000, rate := ⟨0, 1⟩, anchor := 1250000, anchorStated := false }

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

end TaxCus.Tables.NtbReward65_4_19
