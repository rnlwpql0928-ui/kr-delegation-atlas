/-
@source law_id=001565 mst=280405 ef_yd=20260701 article=55 block_sha256=ceaee658b04647a3f6b4cc05113d01dc7a755917a4c999b45ff758bad0af4b9a
소득세법 제55조제1항 종합소득 세율표
node: KR:act:001565:20260701#55-1
원문: 법제처 get_article 응답 src/lawgokr/015_art_소득세법_55.json (sha256 bc1bc198dbb4e356c1132b8adf73177a8156f0e7ded1f0ffd955909b2b895696)
생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Bracket

namespace TaxCus.Tables.IncomeTax55
open TaxCus

/-- 원문 줄 0: 「1,400만원 이하」 「과세표준의 6퍼센트」 -/
def r0 : Bracket :=
  { lo := 0, loIncl := true, hi := some 14000000, hiIncl := true, base := 0, rate := ⟨6, 100⟩, anchor := 0, anchorStated := false }

/-- 원문 줄 1: 「1,400만원 초과 5,000만원 이하」 「84만원 + (1,400만원을 초과하는 금액의 15퍼센트)」 -/
def r1 : Bracket :=
  { lo := 14000000, loIncl := false, hi := some 50000000, hiIncl := true, base := 840000, rate := ⟨15, 100⟩, anchor := 14000000, anchorStated := true }

/-- 원문 줄 2: 「5,000만원 초과 8,800만원 이하」 「624만원 + (5,000만원을 초과하는 금액의 24퍼센트)」 -/
def r2 : Bracket :=
  { lo := 50000000, loIncl := false, hi := some 88000000, hiIncl := true, base := 6240000, rate := ⟨24, 100⟩, anchor := 50000000, anchorStated := true }

/-- 원문 줄 3: 「8,800만원 초과 1억5천만원 이하」 「1,536만원 + (8,800만원을 초과하는 금액의 35퍼센트)」 -/
def r3 : Bracket :=
  { lo := 88000000, loIncl := false, hi := some 150000000, hiIncl := true, base := 15360000, rate := ⟨35, 100⟩, anchor := 88000000, anchorStated := true }

/-- 원문 줄 4: 「1억5천만원 초과 3억원 이하」 「3,706만원 + (1억5천만원을 초과하는 금액의 38퍼센트)」 -/
def r4 : Bracket :=
  { lo := 150000000, loIncl := false, hi := some 300000000, hiIncl := true, base := 37060000, rate := ⟨38, 100⟩, anchor := 150000000, anchorStated := true }

/-- 원문 줄 5: 「3억원 초과 5억원 이하」 「9,406만원 + (3억원을 초과하는 금액의 40퍼센트)」 -/
def r5 : Bracket :=
  { lo := 300000000, loIncl := false, hi := some 500000000, hiIncl := true, base := 94060000, rate := ⟨40, 100⟩, anchor := 300000000, anchorStated := true }

/-- 원문 줄 6: 「5억원 초과 10억원 이하」 「1억7,406만원 + (5억원을 초과하는 금액의 42퍼센트)」 -/
def r6 : Bracket :=
  { lo := 500000000, loIncl := false, hi := some 1000000000, hiIncl := true, base := 174060000, rate := ⟨42, 100⟩, anchor := 500000000, anchorStated := true }

/-- 원문 줄 7: 「10억원 초과」 「3억8,406만원 + (10억원을 초과하는 금액의 45퍼센트)」 -/
def r7 : Bracket :=
  { lo := 1000000000, loIncl := false, hi := none, hiIncl := true, base := 384060000, rate := ⟨45, 100⟩, anchor := 1000000000, anchorStated := true }

def rows : List Bracket := [r0, r1, r2, r3, r4, r5, r6, r7]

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

end TaxCus.Tables.IncomeTax55
