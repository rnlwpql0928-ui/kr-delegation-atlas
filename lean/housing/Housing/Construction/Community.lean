import Housing.Core.Bracket

/-!
# 주택건설기준 등에 관한 규정 제55조의2 — 주민공동시설

@source doc=주택건설기준 등에 관한 규정 제55조의2 file=kr/주택건설기준등에관한규정/대통령령.md via=legalize-kr(법제처 원문 사본) fetched=2026-12-11T00:45+09:00

원문 발췌:
- ①: 「100세대 이상의 주택을 건설하는 주택단지에는 다음 각 호에 따라 산정한 면적 이상의 주민공동시설을 설치하여야 한다.」
  - 1. 「100세대 이상 1,000세대 미만: 세대당 2.5제곱미터를 더한 면적」
  - 2. 「1,000세대 이상: 500제곱미터에 세대당 2제곱미터를 더한 면적」
- ③: 「… 다음 각 호의 구분에 따른 시설이 포함되어야 한다.」
  - 1. 「150세대 이상: 경로당, 어린이놀이터」
  - 2. 「300세대 이상: 경로당, 어린이놀이터, 어린이집」
  - 3. 「500세대 이상: 경로당, 어린이놀이터, 어린이집, 주민운동시설, 작은도서관, 다함께돌봄센터」

면적은 0.1제곱미터 단위 자연수로 옮겼다(2.5제곱미터 = 25). 원문 수는 그대로다.

이 모듈이 증명하는 것:
1. ①의 두 호가 100세대 이상을 빈틈·겹침 없이 나눈다(`area_tiles`).
2. ①제2호의 「500제곱미터」는 1,000세대에서 두 식이 같아지는 수다(`area_meet`). 그래서 최소 면적은 세대수가 늘 때 줄지 않는다(`area_mono`).
3. ③의 세 호는 「이상」만 써서 겹친다(예: 400세대는 제1호·제2호에 함께 든다, `facility_overlap`). 다만 뒤 호의 시설 목록이
   앞 호의 목록을 모두 담아서(`facility_nested`), 겹친 호들을 함께 적용한 시설은 가장 높은 호의 시설과 같다(`facility_union_eq_top`).
-/

namespace Housing.Construction

open Housing

/-- ①의 두 호(세대수 칸, 원문 비교말 그대로). -/
def areaRows : List Cond :=
  [ [(.ge, 100), (.lt, 1000)],
    [(.ge, 1000)] ]

/-- 1. 100세대 이상에서 빈틈·겹침 없음. -/
theorem area_tiles : Cond.tilesFrom 100 areaRows = true := by decide

/-- ①제1호 면적(0.1제곱미터 단위): 세대당 2.5제곱미터. -/
def area1 (n : Nat) : Nat := 25 * n
/-- ①제2호 면적(0.1제곱미터 단위): 500제곱미터에 세대당 2제곱미터. -/
def area2 (n : Nat) : Nat := 5000 + 20 * n

/-- 2. 1,000세대(제2호 아래 문턱)에서 두 식이 같다. -/
theorem area_meet : area1 1000 = area2 1000 := by decide

/-- 세대수 `n`의 최소 면적(100세대 미만은 0). -/
def minArea (n : Nat) : Nat :=
  if n < 100 then 0 else if n < 1000 then area1 n else area2 n

/-- 2. 최소 면적은 세대수가 늘 때 줄지 않는다. -/
theorem area_mono (n m : Nat) (h : n ≤ m) : minArea n ≤ minArea m := by
  unfold minArea area1 area2
  repeat' split
  all_goals omega

/-- ③ 시설 이름(원문: 경로당·어린이놀이터·어린이집·주민운동시설·작은도서관·다함께돌봄센터). -/
inductive Facility where
  | seniorCenter    -- 경로당
  | playground      -- 어린이놀이터
  | daycare         -- 어린이집
  | fitness         -- 주민운동시설
  | smallLibrary    -- 작은도서관
  | careCenter      -- 다함께돌봄센터
  deriving DecidableEq, Repr

/-- ③의 세 호: 세대수 칸과 시설 목록. -/
def facilityRows : List (Cond × List Facility) :=
  [ ([(.ge, 150)], [.seniorCenter, .playground]),
    ([(.ge, 300)], [.seniorCenter, .playground, .daycare]),
    ([(.ge, 500)], [.seniorCenter, .playground, .daycare, .fitness, .smallLibrary, .careCenter]) ]

/-- 3. 겹침이 있다: 400세대에 두 호가 걸린다. -/
theorem facility_overlap : Cond.hits (facilityRows.map Prod.fst) 400 = 2 := by decide

/-- 앞 목록이 뒤 목록에 모두 들어 있다. -/
def nested : List (List Facility) → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest => a.all (fun f => b.contains f) && nested (b :: rest)

/-- 3. 뒤 호의 시설이 앞 호의 시설을 모두 담는다. -/
theorem facility_nested : nested (facilityRows.map Prod.snd) = true := by decide

/-- 세대수 `n`에 걸린 호들의 시설을 모두 모은 것. -/
def required (n : Nat) : List Facility :=
  (facilityRows.filter (fun r => Cond.holds r.1 n)).foldl (fun acc r => acc ++ r.2.filter (fun f => !acc.contains f)) []

/-- 걸린 호 가운데 가장 뒤(문턱이 가장 높은) 호의 시설. -/
def topRequired (n : Nat) : List Facility :=
  ((facilityRows.filter (fun r => Cond.holds r.1 n)).getLast?.map Prod.snd).getD []

/-- 3. 모든 자연수 세대수 `n`에서 겹친 호를 함께 적용한 결과는 가장 높은 호의 시설과 같다. -/
theorem facility_union_eq_top_all (n : Nat) : required n = topRequired n := by
  by_cases h1 : 150 ≤ n <;> by_cases h2 : 300 ≤ n <;> by_cases h3 : 500 ≤ n
  all_goals first | omega | simp [required, topRequired, facilityRows, Cond.holds, Cmp.holds, h1, h2, h3]

/-- 3. 원문 세대수 문턱 근처(149·150·299·300·499·500·10000)에서 겹친 호를 함께 적용한 결과는 가장 높은 호의 시설과 같다. -/
theorem facility_union_eq_top :
    [149, 150, 299, 300, 499, 500, 10000].all (fun n => required n == topRequired n) = true := by decide

end Housing.Construction
