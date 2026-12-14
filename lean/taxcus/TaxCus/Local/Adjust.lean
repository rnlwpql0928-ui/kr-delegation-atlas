/-
@source law_id=001649 mst=282559 ef_yd=20260701 article=14
@source law_id=001649 mst=282559 ef_yd=20260701 article=28
@source law_id=001649 mst=282559 ef_yd=20260701 article=78
@source law_id=001649 mst=282559 ef_yd=20260701 article=81
@source law_id=001649 mst=282559 ef_yd=20260701 article=84_3
@source law_id=001649 mst=282559 ef_yd=20260701 article=92
@source law_id=001649 mst=282559 ef_yd=20260701 article=103_3
@source law_id=001649 mst=282559 ef_yd=20260701 article=103_20
@source law_id=001649 mst=282559 ef_yd=20260701 article=111
@source law_id=001649 mst=282559 ef_yd=20260701 article=146
@source law_id=001649 mst=282559 ef_yd=20260701 article=151
지방세법 표준세율과 조례 가감 범위(상위법 숫자). 글은 legalize-kr 사본(법제처 mst 282559와 같은 판)에서 옮겼고,
인용마다 법제처 현행 전문(lsInfoR.do 응답)과 글자 맞대기 결과를 results/taxcus/t1/local_quotes_check.json에 둔다.
노드 id는 spec/ids.md 규격(항 없는 조의 글은 항 0). 손으로 옮긴 모듈(생성기 아님). 조례 값과 맞대기는 기초 갈래 몫이고,
여기에는 맞대기에 쓸 범위 함수(`withinRel`·`withinCap`·`rowsWithin`)와 그 시험만 둔다.
-/
import TaxCus.Bracket
import TaxCus.Tables.LocalIncome92
import TaxCus.Tables.LocalCorp103_20_1
import TaxCus.Tables.LocalCorp103_20_2
import TaxCus.Tables.PropTax111_LandGen
import TaxCus.Tables.PropTax111_LandSep
import TaxCus.Tables.PropTax111_House

namespace TaxCus.Local
open TaxCus

/-- 가감 한도의 꼴: 표준세율의 r 범위에서 가감 / ○원을 넘지 않는 범위 / 그 세율의 r 범위에서 인하. -/
inductive Limit where
  | rel (r : Ratio)
  | cap (won : Nat)
  | cut (r : Ratio)
  deriving Repr, DecidableEq

/-- 가감 조항 하나: 그 자리, 가감 대상 세율 자리, 한도, 조례로 정하는가(아니면 대통령령), 원문. -/
structure Clause where
  node : String
  targets : List String
  limit : Limit
  byOrdinance : Bool
  quote : String
  deriving Repr

def L : String := "KR:act:001649:20260701"

def clauses : List Clause :=
  [ { node := L ++ "#14-0", targets := [L ++ "#11", L ++ "#12"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 조례로 정하는 바에 따라 취득세의 세율을 제11조와 제12조에 따른 세율의 100분의 50의 범위에서 가감할 수 있다." },
    { node := L ++ "#28-6", targets := [L ++ "#28-1-1"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 조례로 정하는 바에 따라 등록면허세의 세율을 제1항제1호에 따른 표준세율의 100분의 50의 범위에서 가감할 수 있다." },
    { node := L ++ "#78-1", targets := [L ++ "#78-1"], limit := .cap 10000, byOrdinance := true,
      quote := "개인분의 세율은 1만원을 초과하지 아니하는 범위에서 지방자치단체의 장이 조례로 정한다." },
    { node := L ++ "#78-2", targets := [L ++ "#78-1"], limit := .cap 15000, byOrdinance := true,
      quote := "제1항에도 불구하고 주민의 청구가 있는 경우에는 개인분의 세율을 1만5천원을 초과하지 아니하는 범위에서 조례로 읍ㆍ면ㆍ동별로 달리 정할 수 있다." },
    { node := L ++ "#81-2", targets := [L ++ "#81-1-1", L ++ "#81-1-2"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 조례로 정하는 바에 따라 제1항제1호 및 같은 항 제2호 본문의 세율을 각각 100분의 50 범위에서 가감할 수 있다." },
    { node := L ++ "#84_3-2", targets := [L ++ "#84_3-1"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 조례로 정하는 바에 따라 종업원분의 세율을 제1항에 따른 표준세율의 100분의 50의 범위에서 가감할 수 있다." },
    { node := L ++ "#92-2", targets := [L ++ "#92-1"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 조례로 정하는 바에 따라 종합소득에 대한 개인지방소득세의 세율을 제1항에 따른 표준세율의 100분의 50의 범위에서 가감할 수 있다." },
    { node := L ++ "#103_3-4", targets := [L ++ "#103_3-1"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 조례로 정하는 바에 따라 양도소득에 대한 개인지방소득세의 세율을 제1항에 따른 표준세율의 100분의 50의 범위에서 가감할 수 있다." },
    { node := L ++ "#103_3-7", targets := [L ++ "#103_3-1-13"], limit := .cut ⟨75, 100⟩, byOrdinance := false,
      quote := "제1항제13호에 따른 세율은 자본시장 육성 등을 위하여 필요한 경우 그 세율의 100분의 75의 범위에서 대통령령으로 정하는 바에 따라 인하할 수 있다." },
    { node := L ++ "#103_20-2", targets := [L ++ "#103_20-1"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 조례로 정하는 바에 따라 각 사업연도의 소득에 대한 법인지방소득세의 세율을 제1항에 따른 표준세율의 100분의 50의 범위에서 가감할 수 있다." },
    { node := L ++ "#111-3", targets := [L ++ "#111-1"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 특별한 재정수요나 재해 등의 발생으로 재산세의 세율 조정이 불가피하다고 인정되는 경우 조례로 정하는 바에 따라 제1항의 표준세율의 100분의 50의 범위에서 가감할 수 있다." },
    { node := L ++ "#146-5", targets := [L ++ "#146-1", L ++ "#146-2", L ++ "#146-3"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 조례로 정하는 바에 따라 지역자원시설세의 세율을 제1항부터 제3항까지의 규정에 따른 표준세율의 100분의 50의 범위에서 가감할 수 있다." },
    { node := L ++ "#151-2", targets := [L ++ "#151-1"], limit := .rel ⟨50, 100⟩, byOrdinance := true,
      quote := "지방자치단체의 장은 지방교육투자재원의 조달을 위하여 필요한 경우에는 해당 지방자치단체의 조례로 정하는 바에 따라 지방교육세의 세율을 제1항(같은 항 제3호는 제외한다)의 표준세율의 100분의 50의 범위에서 가감할 수 있다." } ]

/-- 표준세율 값(비율) 하나: 자리, 값, 원문. -/
structure StdRate where
  node : String
  rate : Ratio
  quote : String
  deriving Repr

def stdRates : List StdRate :=
  [ { node := L ++ "#84_3-1", rate := ⟨5, 1000⟩, quote := "종업원분의 표준세율은 종업원 급여총액의 1천분의 5로 한다." },
    { node := L ++ "#111-1-1-3", rate := ⟨7, 10000⟩, quote := "제106조제1항제3호가목에 해당하는 전ㆍ답ㆍ과수원ㆍ목장용지 및 같은 호 나목에 해당하는 임야: 과세표준의 1천분의 0.7" },
    { node := L ++ "#111-1-1-3", rate := ⟨40, 1000⟩, quote := "제106조제1항제3호다목에 해당하는 골프장용 토지 및 고급오락장용 토지: 과세표준의 1천분의 40" },
    { node := L ++ "#111-1-1-3", rate := ⟨2, 1000⟩, quote := "그 밖의 토지: 과세표준의 1천분의 2" },
    { node := L ++ "#111-1-2-1", rate := ⟨40, 1000⟩, quote := "제13조제5항에 따른 골프장, 고급오락장용 건축물: 과세표준의 1천분의 40" },
    { node := L ++ "#111-1-2-3", rate := ⟨25, 10000⟩, quote := "그 밖의 건축물: 과세표준의 1천분의 2.5" },
    { node := L ++ "#111-1-4-1", rate := ⟨50, 1000⟩, quote := "제13조제5항제5호에 따른 고급선박: 과세표준의 1천분의 50" },
    { node := L ++ "#111-1-4-2", rate := ⟨3, 1000⟩, quote := "그 밖의 선박: 과세표준의 1천분의 3" },
    { node := L ++ "#111-1-5", rate := ⟨3, 1000⟩, quote := "항공기: 과세표준의 1천분의 3" } ]

/-- 표준세율 값(정액, 원) 하나. -/
structure StdAmount where
  node : String
  won : Nat
  quote : String
  deriving Repr

def stdAmounts : List StdAmount :=
  [ { node := L ++ "#81-1-1-1", won := 50000, quote := "사업주가 개인인 사업소: 5만원" },
    { node := L ++ "#81-1-1-2", won := 50000, quote := "자본금액 또는 출자금액이 30억원 이하인 법인: 5만원" },
    { node := L ++ "#81-1-1-2", won := 100000, quote := "자본금액 또는 출자금액이 30억원 초과 50억원 이하인 법인: 10만원" },
    { node := L ++ "#81-1-1-2", won := 200000, quote := "자본금액 또는 출자금액이 50억원을 초과하는 법인: 20만원" } ]

/-- 표준세율 표(누진표)가 있는 자리와 그 Lean 표. -/
def stdTables : List (String × List Bracket) :=
  [ (L ++ "#92-1", Tables.LocalIncome92.rows),
    (L ++ "#103_20-1-1", Tables.LocalCorp103_20_1.rows),
    (L ++ "#103_20-1-2", Tables.LocalCorp103_20_2.rows),
    (L ++ "#111-1-1-1", Tables.PropTax111_LandGen.rows),
    (L ++ "#111-1-1-2", Tables.PropTax111_LandSep.rows),
    (L ++ "#111-1-3-2", Tables.PropTax111_House.rows) ]

/-- 조례 세율 `o`가 표준세율 `s`의 `r` 범위 안이다: s × (1 − r) ≤ o ≤ s × (1 + r). 분모 0 및 r > 1은 거짓. -/
def withinRel (s r o : Ratio) : Bool :=
  s.den != 0 && r.den != 0 && o.den != 0 && decide (r.num ≤ r.den) &&
  decide (s.num * (r.den - r.num) * o.den ≤ o.num * s.den * r.den) &&
  decide (o.num * s.den * r.den ≤ s.num * (r.den + r.num) * o.den)

/-- 조례 금액이 상한을 넘지 않는다. -/
def withinCap (cap o : Nat) : Bool := decide (o ≤ cap)

def rowsWithinLoop (r : Ratio) : List Bracket → List Bracket → Bool
  | [], [] => true
  | a :: as, b :: bs =>
      a.lo == b.lo && a.loIncl == b.loIncl && a.hi == b.hi && a.hiIncl == b.hiIncl &&
      withinRel a.rate r b.rate && rowsWithinLoop r as bs
  | _, _ => false

/-- 조례 표가 비어 있지 않고 표준 표와 같은 경계를 쓰며, 줄마다 세율이 `r` 범위 안이다(누적액은 조례 세율로 다시 계산되므로 맞대지 않는다). -/
def rowsWithin (r : Ratio) (std ord : List Bracket) : Bool :=
  !std.isEmpty && rowsWithinLoop r std ord

/-- 조례로 가감하는 조항은 모두 「100분의 50」 한도이거나 원 상한이다(조례가 아닌 인하 조항은 제103조의3제7항 하나). -/
theorem ordinance_limits :
    (clauses.filter (·.byOrdinance)).all (fun c => c.limit == .rel ⟨50, 100⟩ || (match c.limit with | .cap _ => true | _ => false)) = true := by
  decide +kernel

theorem clause_count : clauses.length = 13 ∧ (clauses.filter (·.byOrdinance)).length = 12 := by decide +kernel

/-- 표준세율 표는 모두 바른 꼴(①②③)이다(맞대기의 바탕). -/
theorem std_tables_wf : stdTables.all (fun t => wf t.2) = true := by decide +kernel

-- 범위 함수 시험: 종업원분 표준 1천분의 5, 한도 100분의 50 → 1천분의 2.5 ~ 1천분의 7.5.
example : withinRel ⟨5, 1000⟩ ⟨50, 100⟩ ⟨25, 10000⟩ = true := by decide +kernel
example : withinRel ⟨5, 1000⟩ ⟨50, 100⟩ ⟨75, 10000⟩ = true := by decide +kernel
example : withinRel ⟨5, 1000⟩ ⟨50, 100⟩ ⟨8, 1000⟩ = false := by decide +kernel
example : withinRel ⟨5, 1000⟩ ⟨50, 100⟩ ⟨2, 1000⟩ = false := by decide +kernel
example : withinRel ⟨5, 1000⟩ ⟨50, 100⟩ ⟨0, 0⟩ = false := by decide +kernel
example : withinRel ⟨5, 0⟩ ⟨50, 100⟩ ⟨5, 1000⟩ = false := by decide +kernel
example : withinRel ⟨5, 1000⟩ ⟨150, 100⟩ ⟨5, 1000⟩ = false := by decide +kernel
example : withinCap 10000 10000 = true := by decide +kernel
example : withinCap 10000 11000 = false := by decide +kernel
example : rowsWithin ⟨50, 100⟩ [] [] = false := by decide +kernel

/-- 개인지방소득세 표준 표의 세율을 줄마다 1.5배로 한 조례 표는 범위 안, 1.6배면 밖이다. -/
def times (k : Ratio) (rows : List Bracket) : List Bracket :=
  rows.map (fun b => { b with rate := ⟨b.rate.num * k.num, b.rate.den * k.den⟩ })

example : rowsWithin ⟨50, 100⟩ Tables.LocalIncome92.rows (times ⟨150, 100⟩ Tables.LocalIncome92.rows) = true := by decide +kernel
example : rowsWithin ⟨50, 100⟩ Tables.LocalIncome92.rows (times ⟨160, 100⟩ Tables.LocalIncome92.rows) = false := by decide +kernel

end TaxCus.Local
