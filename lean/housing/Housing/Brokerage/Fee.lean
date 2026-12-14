import Housing.Core.Bracket

/-!
# 공인중개사법 시행규칙 별표 1 — 주택 중개보수 상한요율

@source doc=공인중개사법 시행규칙 별표1 law_id=007292 mst=288753 ef_yd=20260828 id=KR:rule:007292:20260828#byeolpyo-1 via=get_attached_form(mst=288753,ef_yd=20260828,no=1) fetched=2026-12-11T00:47+09:00 pdf=flSeq=168170253(미대조)
@source doc=공인중개사법 시행규칙 제20조 law_id=007292 mst=288753 ef_yd=20260828 id=KR:rule:007292:20260828#20 via=get_article(mst=288753,no=20) fetched=2026-12-11T00:48+09:00

원문 칸(별표 1, 「주택 중개보수 상한요율(제20조제1항 관련)」):

| 거래내용 | 거래금액 | 상한요율 | 한도액 |
|---|---|---|---|
| 매매ㆍ교환 | 5천만원 미만 | 1천분의 6 | 25만원 |
| | 5천만원 이상 2억원 미만 | 1천분의 5 | 80만원 |
| | 2억원 이상 9억원 미만 | 1천분의 4 | |
| | 9억원 이상 12억원 미만 | 1천분의 5 | |
| | 12억원 이상 15억원 미만 | 1천분의 6 | |
| | 15억원 이상 | 1천분의 7 | |
| 2. 임대차 등 | 5천만원 미만 | 1천분의 5 | 20만원 |
| | 5천만원 이상 1억원 미만 | 1천분의 4 | 30만원 |
| | 1억원 이상 6억원 미만 | 1천분의 3 | |
| | 6억원 이상 12억원 미만 | 1천분의 4 | |
| | 12억원 이상 15억원 미만 | 1천분의 5 | |
| | 15억원 이상 | 1천분의 6 | |

금액 단위는 원이다(「5천만원」 = 50000000). 상한 금액은 원 미만을 버린 `요율 × 금액 / 1000`과 한도액 가운데 작은 것으로
옮겼다. 원 미만 처리는 원문에 없다(옮긴이 가정, `docs/housing.md` 한계).

이 모듈이 증명하는 것(결론이 아니라 표의 성질):
1. 두 거래내용 칸 모두 모든 거래금액을 빈틈·겹침 없이 나눈다(`sale_tiles`, `lease_tiles` → `Cond.tiles_exactly_one`).
2. 경계마다 「이상」과 「미만」이 짝을 이룬다(1에 들어 있음: 빈틈·겹침이 없으면 한쪽만 닫힌다).
3. 한도액이 있는 칸의 한도액은 다음 칸 요율 × 그 칸의 위 끝과 같다(`sale_caps_meet`, `lease_caps_meet`).
4. 그래서 상한 금액은 거래금액이 커질 때 줄지 않는다(`saleCap_mono`, `leaseCap_mono`, 모든 금액).
5. 제20조제5항제1호의 「5천만원 미만」(70배 계산으로 바뀌는 문턱)은 별표 1 임대차 첫 경계와 같은 수다(`art20_5_1_eq_lease_first_boundary`).
-/

namespace Housing.Brokerage

open Housing

/-- 별표 1의 한 줄: 거래금액 칸(원문 비교말 그대로), 상한요율(1천분의 N의 N), 한도액(원). -/
structure Row where
  cond : Cond
  permille : Nat
  cap : Option Nat
  deriving Repr

/-- 별표 1 「매매ㆍ교환」 여섯 줄. -/
def saleTable : List Row :=
  [ ⟨[(.lt, 50000000)], 6, some 250000⟩,
    ⟨[(.ge, 50000000), (.lt, 200000000)], 5, some 800000⟩,
    ⟨[(.ge, 200000000), (.lt, 900000000)], 4, none⟩,
    ⟨[(.ge, 900000000), (.lt, 1200000000)], 5, none⟩,
    ⟨[(.ge, 1200000000), (.lt, 1500000000)], 6, none⟩,
    ⟨[(.ge, 1500000000)], 7, none⟩ ]

/-- 별표 1 「2. 임대차 등」 여섯 줄. -/
def leaseTable : List Row :=
  [ ⟨[(.lt, 50000000)], 5, some 200000⟩,
    ⟨[(.ge, 50000000), (.lt, 100000000)], 4, some 300000⟩,
    ⟨[(.ge, 100000000), (.lt, 600000000)], 3, none⟩,
    ⟨[(.ge, 600000000), (.lt, 1200000000)], 4, none⟩,
    ⟨[(.ge, 1200000000), (.lt, 1500000000)], 5, none⟩,
    ⟨[(.ge, 1500000000)], 6, none⟩ ]

/-- 1. 빈틈·겹침 없음(매매ㆍ교환). -/
theorem sale_tiles : Cond.tiles (saleTable.map Row.cond) = true := by decide

/-- 1. 빈틈·겹침 없음(임대차 등). -/
theorem lease_tiles : Cond.tiles (leaseTable.map Row.cond) = true := by decide

/-- 모든 거래금액에서 매매ㆍ교환 칸이 정확히 하나 걸린다. -/
theorem sale_exactly_one (x : Nat) :
    ((saleTable.map Row.cond).filter (fun c => Cond.holds c x)).length = 1 :=
  Cond.tiles_exactly_one _ sale_tiles x

/-- 모든 거래금액에서 임대차 칸이 정확히 하나 걸린다. -/
theorem lease_exactly_one (x : Nat) :
    ((leaseTable.map Row.cond).filter (fun c => Cond.holds c x)).length = 1 :=
  Cond.tiles_exactly_one _ lease_tiles x

/-- 칸의 위 끝(「… 미만」의 수). 위가 열린 칸은 `none`. -/
def Row.upper (r : Row) : Option Nat := (Cond.toIval r.cond).hi

/-- 3. 한도액이 있는 칸마다: 한도액 = 다음 칸 요율 × 이 칸 위 끝 / 1000. -/
def capsMeet : List Row → Bool
  | [] => true
  | [_] => true
  | r :: s :: rest =>
    (match r.cap, r.upper with
     | some c, some b => c == s.permille * b / 1000
     | none, _ => true
     | some _, none => false) && capsMeet (s :: rest)

theorem sale_caps_meet : capsMeet saleTable = true := by decide

theorem lease_caps_meet : capsMeet leaseTable = true := by decide

/-- 한 줄의 상한 금액(원 미만 버림). -/
def Row.fee (r : Row) (x : Nat) : Nat :=
  match r.cap with
  | none => r.permille * x / 1000
  | some c => min (r.permille * x / 1000) c

/-- 표에서 `x`가 걸린 첫 줄의 상한 금액(걸린 줄이 없으면 0). -/
def capOf : List Row → Nat → Nat
  | [], _ => 0
  | r :: rs, x => if Cond.holds r.cond x then r.fee x else capOf rs x

/-- 증명용: saleTable의 상한 금액을 위 끝만 차례로 묻는 꼴로 다시 적음(`sale_eq_chain`이 모든 금액에서 같음을 보임). -/
def saleChain (x : Nat) : Nat :=
  if x < 50000000 then min (6 * x / 1000) 250000
  else if x < 200000000 then min (5 * x / 1000) 800000
  else if x < 900000000 then 4 * x / 1000
  else if x < 1200000000 then 5 * x / 1000
  else if x < 1500000000 then 6 * x / 1000
  else 7 * x / 1000

theorem sale_eq_chain (x : Nat) : capOf saleTable x = saleChain x := by
  unfold saleChain
  by_cases h1 : x < 50000000
  · simp [capOf, saleTable, Row.fee, Cond.holds, Cmp.holds, h1]
  have g1 : 50000000 ≤ x := by omega
  by_cases h2 : x < 200000000
  · simp [capOf, saleTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2]
  have g2 : 200000000 ≤ x := by omega
  by_cases h3 : x < 900000000
  · simp [capOf, saleTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3]
  have g3 : 900000000 ≤ x := by omega
  by_cases h4 : x < 1200000000
  · simp [capOf, saleTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3, g3, h4]
  have g4 : 1200000000 ≤ x := by omega
  by_cases h5 : x < 1500000000
  · simp [capOf, saleTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3, g3, h4, g4, h5]
  have g5 : 1500000000 ≤ x := by omega
  simp [capOf, saleTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3, g3, h4, g4, h5, g5]

private theorem mono_of_step (f : Nat → Nat) (hstep : ∀ n, f n ≤ f (n + 1)) (x y : Nat)
    (h : x ≤ y) : f x ≤ f y := by
  induction h with
  | refl => exact Nat.le_refl _
  | step _ ih => exact Nat.le_trans ih (hstep _)

private theorem saleChain_step (n : Nat) : saleChain n ≤ saleChain (n + 1) := by
  unfold saleChain
  by_cases h1 : n + 1 < 50000000
  · have h0 : n < 50000000 := by omega
    simp only [h0, h1, ↓reduceIte]; omega
  by_cases e1 : n < 50000000
  · have : n = 49999999 := by omega
    subst this; decide
  by_cases h2 : n + 1 < 200000000
  · have h0 : n < 200000000 := by omega
    simp only [e1, h1, h0, h2, ↓reduceIte]; omega
  by_cases e2 : n < 200000000
  · have : n = 199999999 := by omega
    subst this; decide
  by_cases h3 : n + 1 < 900000000
  · have h0 : n < 900000000 := by omega
    simp only [e1, h1, e2, h2, h0, h3, ↓reduceIte]; omega
  by_cases e3 : n < 900000000
  · have : n = 899999999 := by omega
    subst this; decide
  by_cases h4 : n + 1 < 1200000000
  · have h0 : n < 1200000000 := by omega
    simp only [e1, h1, e2, h2, e3, h3, h0, h4, ↓reduceIte]; omega
  by_cases e4 : n < 1200000000
  · have : n = 1199999999 := by omega
    subst this; decide
  by_cases h5 : n + 1 < 1500000000
  · have h0 : n < 1500000000 := by omega
    simp only [e1, h1, e2, h2, e3, h3, e4, h4, h0, h5, ↓reduceIte]; omega
  by_cases e5 : n < 1500000000
  · have : n = 1499999999 := by omega
    subst this; decide
  simp only [e1, h1, e2, h2, e3, h3, e4, h4, e5, h5, ↓reduceIte]; omega

theorem saleChain_mono (x y : Nat) (h : x ≤ y) : saleChain x ≤ saleChain y :=
  mono_of_step saleChain saleChain_step x y h

/-- 4. 매매ㆍ교환 상한 금액은 거래금액이 커질 때 줄지 않는다(모든 금액). -/
theorem saleCap_mono (x y : Nat) (h : x ≤ y) : capOf saleTable x ≤ capOf saleTable y := by
  rw [sale_eq_chain, sale_eq_chain]
  exact saleChain_mono x y h

/-- 증명용: leaseTable의 상한 금액을 위 끝만 차례로 묻는 꼴로 다시 적음(`lease_eq_chain`이 모든 금액에서 같음을 보임). -/
def leaseChain (x : Nat) : Nat :=
  if x < 50000000 then min (5 * x / 1000) 200000
  else if x < 100000000 then min (4 * x / 1000) 300000
  else if x < 600000000 then 3 * x / 1000
  else if x < 1200000000 then 4 * x / 1000
  else if x < 1500000000 then 5 * x / 1000
  else 6 * x / 1000

theorem lease_eq_chain (x : Nat) : capOf leaseTable x = leaseChain x := by
  unfold leaseChain
  by_cases h1 : x < 50000000
  · simp [capOf, leaseTable, Row.fee, Cond.holds, Cmp.holds, h1]
  have g1 : 50000000 ≤ x := by omega
  by_cases h2 : x < 100000000
  · simp [capOf, leaseTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2]
  have g2 : 100000000 ≤ x := by omega
  by_cases h3 : x < 600000000
  · simp [capOf, leaseTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3]
  have g3 : 600000000 ≤ x := by omega
  by_cases h4 : x < 1200000000
  · simp [capOf, leaseTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3, g3, h4]
  have g4 : 1200000000 ≤ x := by omega
  by_cases h5 : x < 1500000000
  · simp [capOf, leaseTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3, g3, h4, g4, h5]
  have g5 : 1500000000 ≤ x := by omega
  simp [capOf, leaseTable, Row.fee, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3, g3, h4, g4, h5, g5]

private theorem leaseChain_step (n : Nat) : leaseChain n ≤ leaseChain (n + 1) := by
  unfold leaseChain
  by_cases h1 : n + 1 < 50000000
  · have h0 : n < 50000000 := by omega
    simp only [h0, h1, ↓reduceIte]; omega
  by_cases e1 : n < 50000000
  · have : n = 49999999 := by omega
    subst this; decide
  by_cases h2 : n + 1 < 100000000
  · have h0 : n < 100000000 := by omega
    simp only [e1, h1, h0, h2, ↓reduceIte]; omega
  by_cases e2 : n < 100000000
  · have : n = 99999999 := by omega
    subst this; decide
  by_cases h3 : n + 1 < 600000000
  · have h0 : n < 600000000 := by omega
    simp only [e1, h1, e2, h2, h0, h3, ↓reduceIte]; omega
  by_cases e3 : n < 600000000
  · have : n = 599999999 := by omega
    subst this; decide
  by_cases h4 : n + 1 < 1200000000
  · have h0 : n < 1200000000 := by omega
    simp only [e1, h1, e2, h2, e3, h3, h0, h4, ↓reduceIte]; omega
  by_cases e4 : n < 1200000000
  · have : n = 1199999999 := by omega
    subst this; decide
  by_cases h5 : n + 1 < 1500000000
  · have h0 : n < 1500000000 := by omega
    simp only [e1, h1, e2, h2, e3, h3, e4, h4, h0, h5, ↓reduceIte]; omega
  by_cases e5 : n < 1500000000
  · have : n = 1499999999 := by omega
    subst this; decide
  simp only [e1, h1, e2, h2, e3, h3, e4, h4, e5, h5, ↓reduceIte]; omega

theorem leaseChain_mono (x y : Nat) (h : x ≤ y) : leaseChain x ≤ leaseChain y :=
  mono_of_step leaseChain leaseChain_step x y h

/-- 4. 임대차 등 상한 금액은 거래금액이 커질 때 줄지 않는다(모든 금액). -/
theorem leaseCap_mono (x y : Nat) (h : x ≤ y) : capOf leaseTable x ≤ capOf leaseTable y := by
  rw [lease_eq_chain, lease_eq_chain]
  exact leaseChain_mono x y h

/-! ## 제20조제5항제1호 — 보증금 외 차임이 있는 임대차의 거래금액

원문: 「월 단위의 차임액에 100을 곱한 금액을 보증금에 합산한 금액을 거래금액으로 한다. 다만, 본문의 규정에 따라
합산한 금액이 5천만원 미만인 경우에는 … 월 단위의 차임액에 70을 곱한 금액과 보증금을 합산한 금액을 거래금액으로 한다.」 -/

/-- 제20조⑤1의 문턱 「5천만원 미만」(별표 1과 따로 적은 수). -/
def art20_5_1_threshold : Nat := 50000000

/-- 제20조⑤1의 거래금액. -/
def leaseAmount (deposit monthly : Nat) : Nat :=
  if deposit + 100 * monthly < art20_5_1_threshold then deposit + 70 * monthly
  else deposit + 100 * monthly

/-- 5. 70배로 바뀌는 문턱은 별표 1 임대차 첫 칸의 위 끝과 같은 수다. -/
theorem art20_5_1_eq_lease_first_boundary :
    (leaseTable.head?.bind Row.upper) = some art20_5_1_threshold := by decide

/-- 70배 계산을 써도 거래금액이 5천만원 미만 칸에서 벗어나지 않는다. -/
theorem leaseAmount_stays (d m : Nat) :
    (leaseAmount d m < art20_5_1_threshold) = (d + 100 * m < art20_5_1_threshold) := by
  unfold leaseAmount art20_5_1_threshold
  apply propext
  split <;> constructor <;> intro hh <;> omega

/-- 차임이 늘면 계산된 거래금액은 줄지 않는다. -/
theorem leaseAmount_mono_monthly (d m m' : Nat) (h : m ≤ m') : leaseAmount d m ≤ leaseAmount d m' := by
  unfold leaseAmount art20_5_1_threshold
  split <;> split <;> omega

/-- 보증금이 늘면 계산된 거래금액은 줄지 않는다. -/
theorem leaseAmount_mono_deposit (d d' m : Nat) (h : d ≤ d') : leaseAmount d m ≤ leaseAmount d' m := by
  unfold leaseAmount art20_5_1_threshold
  split <;> split <;> omega

/-- 예: 보증금 1천만원·월 30만원 → 100배 합 4천만원(5천만원 미만) → 70배 합 3천1백만원. -/
example : leaseAmount 10000000 300000 = 31000000 := by decide

/-- 예: 매매 2억원의 상한 금액 80만원 = 1억9999만9999원의 상한 금액(경계에서 이어짐). -/
example : capOf saleTable 200000000 = 800000 ∧ capOf saleTable 199999999 = 800000 := by decide

end Housing.Brokerage
