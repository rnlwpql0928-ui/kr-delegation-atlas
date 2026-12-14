/-
⑤ 두 문서의 같은 표 맞대기. 생성: tools/taxcus/tables (손으로 고치지 않음)
-/
import TaxCus.Tables.CorpEntertain25
import TaxCus.Tables.CorpTax55_1
import TaxCus.Tables.CorpTax55_2
import TaxCus.Tables.IncomeEntertain35
import TaxCus.Tables.IncomeTax55
import TaxCus.Tables.LocalCorp103_20_1
import TaxCus.Tables.LocalCorp103_20_2
import TaxCus.Tables.LocalIncome92

namespace TaxCus.Tables.Pairs
open TaxCus

/-- 소득세법 제55조제1항 세율표와 지방세법 제92조제1항 개인지방소득세 표준세율표: 경계가 같고 세율·누적액이 10분의 1인가 -/
theorem IncomeTax55_LocalIncome92 : scaledEq 10 IncomeTax55.rows LocalIncome92.rows = true := by decide +kernel

/-- 법인세법 제55조제1항제1호와 지방세법 제103조의20제1항제1호: 경계가 같고 세율·누적액이 10분의 1인가 -/
theorem CorpTax55_1_LocalCorp103_20_1 : scaledEq 10 CorpTax55_1.rows LocalCorp103_20_1.rows = true := by decide +kernel

/-- 법인세법 제55조제1항제2호와 지방세법 제103조의20제1항제2호: 경계가 같고 세율·누적액이 10분의 1인가 -/
theorem CorpTax55_2_LocalCorp103_20_2 : scaledEq 10 CorpTax55_2.rows LocalCorp103_20_2.rows = true := by decide +kernel

/-- 법인세법 제25조제4항제2호와 소득세법 제35조제3항제2호 기업업무추진비 수입금액별 비율표: 같은 경계·같은 값인가 -/
theorem CorpEntertain25_IncomeEntertain35 : scaledEq 1 CorpEntertain25.rows IncomeEntertain35.rows = true := by decide +kernel

end TaxCus.Tables.Pairs
