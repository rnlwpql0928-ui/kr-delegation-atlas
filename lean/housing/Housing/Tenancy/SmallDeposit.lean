/-!
# 주택임대차보호법 제8조 · 시행령 제10조·제11조 — 소액임차인 우선변제

@source doc=주택임대차보호법 제8조 file=kr/주택임대차보호법/법률.md via=legalize-kr(법제처 원문 사본) fetched=2026-12-11T00:45+09:00
@source doc=주택임대차보호법 시행령 제10조·제11조 file=kr/주택임대차보호법/시행령.md via=legalize-kr fetched=2026-12-11T00:45+09:00

원문 발췌:
- 법 제8조③ 단서: 「보증금 중 일정액의 범위와 기준은 주택가액(대지의 가액을 포함한다)의 2분의 1을 넘지 못한다.」
- 시행령 제10조②: 「임차인의 보증금 중 일정액이 주택가액의 2분의 1을 초과하는 경우에는 주택가액의 2분의 1에 해당하는 금액까지만 우선변제권이 있다.」
- 시행령 제10조③: 「… 모두 합한 금액이 주택가액의 2분의 1을 초과하는 경우에는 … 그 주택가액의 2분의 1에 해당하는 금액을 분할한 금액을 …」
- 시행령 제10조① 각 호(일정액): 서울특별시 5천500만원 · 과밀억제권역(서울 제외)·세종·용인·화성·김포 4천800만원 · 광역시(…)·안산·광주·파주·이천·평택 2천800만원 · 그 밖의 지역 2천500만원
- 시행령 제11조 각 호(보증금 상한): 같은 네 지역 구분 · 1억6천500만원 · 1억4천500만원 · 8천500만원 · 7천500만원

이 모듈이 증명하는 것:
1. 법 제8조③ 단서의 「2분의 1」과 시행령 제10조②·③의 「2분의 1」이 같은 비율이다(따로 적은 상수 셋을 맞댐, `half_same`).
2. 제10조②의 상한 적용 뒤 우선변제 금액은 어떤 일정액·주택가액에서도 법 제8조③ 단서의 한도를 넘지 않는다(`capped_within_act`).
3. 제10조와 제11조의 지역 구분 글이 네 호 모두 한 글자도 다르지 않다(`regions_same`).
4. 같은 지역에서 일정액(제10조)은 보증금 상한(제11조) 이하다(`amount_le_deposit`). 지역 순서대로 두 금액 모두 커지지 않는다(`ordered`).
-/

namespace Housing.Tenancy

/-- 비율 `num/den`. -/
structure Ratio where
  num : Nat
  den : Nat
  deriving DecidableEq, Repr

/-- 법 제8조③ 단서 「2분의 1을 넘지 못한다」. -/
def act8_3_cap : Ratio := ⟨1, 2⟩
/-- 시행령 제10조② 「2분의 1을 초과하는 경우 … 2분의 1에 해당하는 금액까지만」. -/
def dec10_2_cap : Ratio := ⟨1, 2⟩
/-- 시행령 제10조③ 「주택가액의 2분의 1에 해당하는 금액을 분할」. -/
def dec10_3_cap : Ratio := ⟨1, 2⟩

/-- 1. 세 자리의 비율이 서로 같다(교차곱으로 비교). -/
theorem half_same :
    act8_3_cap.num * dec10_2_cap.den = dec10_2_cap.num * act8_3_cap.den ∧
    dec10_2_cap.num * dec10_3_cap.den = dec10_3_cap.num * dec10_2_cap.den := by decide

/-- 시행령 제10조②: 일정액 `a`, 주택가액 `v`일 때 우선변제 금액(원 미만 버림). -/
def dec10_2 (a v : Nat) : Nat :=
  if a * dec10_2_cap.den > v * dec10_2_cap.num then v * dec10_2_cap.num / dec10_2_cap.den else a

/-- 2. 제10조② 적용 뒤 금액 × 2 ≤ 주택가액 (= 법 제8조③ 단서 한도 안). -/
theorem capped_within_act (a v : Nat) :
    dec10_2 a v * act8_3_cap.den ≤ v * act8_3_cap.num := by
  unfold dec10_2 dec10_2_cap act8_3_cap
  simp only
  split <;> omega

/-- 지역 구분 네 호(원문 글 그대로). -/
def regions10 : List String :=
  [ "서울특별시",
    "「수도권정비계획법」에 따른 과밀억제권역(서울특별시는 제외한다), 세종특별자치시, 용인시, 화성시 및 김포시",
    "광역시(「수도권정비계획법」에 따른 과밀억제권역에 포함된 지역과 군지역은 제외한다), 안산시, 광주시, 파주시, 이천시 및 평택시",
    "그 밖의 지역" ]

/-- 제11조의 지역 구분 네 호(제10조와 따로 옮겨 적음). -/
def regions11 : List String :=
  [ "서울특별시",
    "「수도권정비계획법」에 따른 과밀억제권역(서울특별시는 제외한다), 세종특별자치시, 용인시, 화성시 및 김포시",
    "광역시(「수도권정비계획법」에 따른 과밀억제권역에 포함된 지역과 군지역은 제외한다), 안산시, 광주시, 파주시, 이천시 및 평택시",
    "그 밖의 지역" ]

/-- 3. 두 조의 지역 구분 글이 같다. -/
theorem regions_same : regions10 = regions11 := rfl

/-- 제10조① 일정액(원), 지역 순서대로. -/
def amount10 : List Nat := [55000000, 48000000, 28000000, 25000000]
/-- 제11조 보증금 상한(원), 지역 순서대로. -/
def deposit11 : List Nat := [165000000, 145000000, 85000000, 75000000]

/-- 4. 같은 지역에서 일정액 ≤ 보증금 상한. -/
theorem amount_le_deposit :
    (List.zip amount10 deposit11).all (fun p => decide (p.1 ≤ p.2)) = true := by decide

/-- 목록이 뒤로 갈수록 커지지 않는다(같거나 작아진다). -/
def nonIncreasing : List Nat → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest => decide (b ≤ a) && nonIncreasing (b :: rest)

/-- 4. 지역 순서(서울 → 과밀억제권역 등 → 광역시 등 → 그 밖)대로 두 금액 모두 커지지 않는다. -/
theorem ordered : nonIncreasing amount10 = true ∧ nonIncreasing deposit11 = true := by decide

end Housing.Tenancy
