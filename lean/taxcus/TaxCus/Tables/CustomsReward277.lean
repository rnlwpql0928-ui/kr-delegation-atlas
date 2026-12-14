/-
@source law_id=002421 mst=283621 ef_yd=20260701 article=277 block_sha256=5dec23fac032112061bc5ba463c07b1bac93bdfe93d7fcd4e49d2793286e4242
관세법 시행령 제277조제4항 포상금 지급 기준표
node: KR:decree:002421:20260701#277-4
원문: 법제처 get_article 응답 src/lawgokr/028_art_관세법령_277.json (sha256 8023ff1ddbcfcb22515800507448df16ff0d66fd8a11303c7b1022ebd812b8a9)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.CustomsReward277
open TaxCus

/-- 원문 줄 0: 「2천만원 이상 5억원 이하」 「100분의 20」 -/
def r0 : Bracket :=
  { lo := 20000000, loIncl := true, hi := some 500000000, hiIncl := true, base := 0, rate := ⟨20, 100⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「5억원 초과 20억원 이하」 「1억원 + 5억원 초과 금액의 100분의 15」 -/
def r1 : Bracket :=
  { lo := 500000000, loIncl := false, hi := some 2000000000, hiIncl := true, base := 100000000, rate := ⟨15, 100⟩, anchor := 500000000, anchorStated := true }

/-- 원문 줄 2: 「20억원 초과 30억원 이하」 「3억2천5백만원 + 20억원 초과 금액의 100분의 10」 -/
def r2 : Bracket :=
  { lo := 2000000000, loIncl := false, hi := some 3000000000, hiIncl := true, base := 325000000, rate := ⟨10, 100⟩, anchor := 2000000000, anchorStated := true }

/-- 원문 줄 3: 「30억원 초과」 「4억2천5백만원 + 30억원 초과 금액의 100분의 5」 -/
def r3 : Bracket :=
  { lo := 3000000000, loIncl := false, hi := none, hiIncl := true, base := 425000000, rate := ⟨5, 100⟩, anchor := 3000000000, anchorStated := true }

def rows : List Bracket := [r0, r1, r2, r3]

/-- ①②③ 0에서 시작해 빈틈·겹침 없이 끝까지 가고, 경계마다 한쪽만 닫혔다. -/
theorem wf_ok : wf rows = true := by decide +kernel

/-- 표가 다루기 시작하는 금액(원). 그 아래 금액은 어느 줄에도 없다. -/
theorem start_eq : startOf rows = 20000000 := by decide +kernel

/-- ①② 시작 금액 이상의 모든 금액(원)이 정확히 한 줄에 들고, 그 아래는 0줄이다. -/
theorem exactlyOne (x : Nat) : ivCount (rows.map Bracket.iv) x = if 20000000 ≤ x then 1 else 0 := by
  rw [wf_exactlyOne wf_ok x, start_eq]

/-- ④ 경계마다 앞 줄 식과 뒤 줄 식이 같은 세액을 준다. -/
theorem cont_ok : cont rows = true := by decide +kernel

/-- 세율 칸의 「○○원을 초과하는 금액」이 그 줄 아래 경계와 같다. -/
theorem anchors_ok : anchorsOk rows = true := by decide +kernel

/-- 세율이 줄마다 줄지 않는가(성질 기록, 후보 아님). -/
theorem rates_mono : ratesMono rows = false := by decide +kernel

end TaxCus.Tables.CustomsReward277
