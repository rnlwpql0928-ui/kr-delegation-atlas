/-!
# 누진 세율표 — 꼴과 다섯 가지 확인

세율표 한 줄(구간)은 아래 경계·위 경계·경계를 닫는 쪽(이상/초과, 이하/미만)·원문에 적힌 누적 세액·세율로
이루어진다. 금액은 원 단위 자연수, 세율은 분수(분자/분모)다. 표 자료는 생성기(`tools/taxcus`)가 원문 표에서
읽어 만든다. 정리가 보장하는 것은 「읽은 표에 대한 성질」이고, 읽기가 옳았다는 증명이 아니다. 줄마다 원문을
함께 실어 사람이 맞대 볼 수 있게 한다.

확인 다섯(발주문 T1):

* ① 덮음과 ② 겹치지 않음: `wf rows = true`이면 모든 금액 `x`(원)를 담는 구간이 정확히 하나다
  (`wf_exactlyOne`). 금액이 원 단위 정수라 「a 초과」는 a+1부터, 「b 미만」은 b-1까지인 정수 구간으로 센다.
* ③ 경계가 한쪽으로만 닫힘: 이웃한 두 줄에서 앞 줄의 위 경계와 뒤 줄의 아래 경계가 같은 값이고,
  둘 가운데 정확히 하나만 그 값을 담는다(`oneSided`, `wf`에 들어 있다).
* ④ 이어짐: 뒤 줄 누적 세액 = 앞 줄 누적 세액 + 앞 줄 너비 × 앞 줄 세율이고, 나누어떨어진다(`cont`).
  이것이 성립하면 경계값에서 앞 줄 식과 뒤 줄 식이 같은 세액을 준다(`cont_boundary`).
* ⑤ 같은 숫자: 두 문서의 표가 같은 경계를 쓰고 세율·누적액이 정해진 배수 관계다(`scaledEq`).

확인이 성립하지 않는 표는 빌드를 깨지 않는다. 생성기가 `… = false` 정리와 처음 어긋난 줄의 값(`contBad`)을
증명해 「불일치 후보」로 남긴다.
-/

namespace TaxCus

/-- 세율: 분자/분모. 6퍼센트 = ⟨6, 100⟩, 1천분의 2.5 = ⟨25, 10000⟩. -/
structure Ratio where
  num : Nat
  den : Nat
  deriving DecidableEq, Repr, Inhabited

/-- 너비 `w`에 세율을 곱한 값(원 미만 버림). -/
def Ratio.apply (r : Ratio) (w : Nat) : Nat := w * r.num / r.den

/-- 너비 `w`에 세율을 곱한 값이 원 단위로 나누어떨어진다. -/
def Ratio.exactOn (r : Ratio) (w : Nat) : Bool := r.den != 0 && (w * r.num) % r.den == 0

/-- 표 한 줄. `lo`·`hi`는 원문 경계값(원), `loIncl`은 「이상」이면 참·「초과」면 거짓(첫 줄은 0부터라 참),
`hiIncl`은 「이하」면 참·「미만」이면 거짓, `hi = none`은 위 경계가 없는 마지막 줄, `base`는 원문에 적힌
앞 구간까지의 누적 세액(첫 줄 0). 세율 칸의 식은 `base + (금액 − anchor) × rate`다. 「○○원을 초과하는 금액의
r」이면 `anchor`는 ○○이고 `anchorStated`가 참, 「과세표준의 r」「거부금액의 r」처럼 금액 전체에 매기면 `anchor`는
0, 고정 금액만 적힌 칸이면 `rate`가 0이고 `anchor`는 그 줄 아래 경계다. -/
structure Bracket where
  lo : Nat
  loIncl : Bool
  hi : Option Nat
  hiIncl : Bool
  base : Nat
  rate : Ratio
  anchor : Nat
  anchorStated : Bool
  deriving DecidableEq, Repr, Inhabited

/-- 정수 구간 [lo, hi] (hi 없으면 끝 없음). -/
structure Iv where
  lo : Nat
  hi : Option Nat
  deriving DecidableEq, Repr, Inhabited

def Iv.mem (i : Iv) (x : Nat) : Bool :=
  decide (i.lo ≤ x) && i.hi.all (fun h => decide (x ≤ h))

/-- 표 한 줄이 담는 정수 금액의 구간. -/
def Bracket.iv (b : Bracket) : Iv :=
  { lo := if b.loIncl then b.lo else b.lo + 1,
    hi := b.hi.map (fun h => if b.hiIncl then h else h - 1) }

/-- 정수 구간들이 `s`에서 시작해 빈틈·겹침 없이 끝까지 간다. -/
def ivChain : Nat → List Iv → Bool
  | _, [] => false
  | s, [i] => i.lo == s && i.hi == none
  | s, i :: j :: rest =>
      i.lo == s && (match i.hi with
        | none => false
        | some h => decide (s ≤ h) && ivChain (h + 1) (j :: rest))

/-- 금액 `x`를 담는 구간 수. -/
def ivCount : List Iv → Nat → Nat
  | [], _ => 0
  | i :: rest, x => (if i.mem x then 1 else 0) + ivCount rest x

theorem ivCount_chain : ∀ (l : List Iv) (s x : Nat), ivChain s l = true →
    ivCount l x = if s ≤ x then 1 else 0
  | [], s, x, h => by simp [ivChain] at h
  | [i], s, x, h => by
      simp only [ivChain, Bool.and_eq_true, beq_iff_eq] at h
      obtain ⟨h1, h2⟩ := h
      by_cases hx : s ≤ x
      · simp [ivCount, Iv.mem, h1, h2, hx]
      · simp [ivCount, Iv.mem, h1, h2, hx]
  | i :: j :: rest, s, x, h => by
      simp only [ivChain, Bool.and_eq_true, beq_iff_eq] at h
      obtain ⟨h1, h2⟩ := h
      cases hh : i.hi with
      | none => simp [hh] at h2
      | some e =>
        simp only [hh, Bool.and_eq_true, decide_eq_true_eq] at h2
        obtain ⟨hse, hc⟩ := h2
        have ih := ivCount_chain (j :: rest) (e + 1) x hc
        show (if i.mem x then 1 else 0) + ivCount (j :: rest) x = if s ≤ x then 1 else 0
        rw [ih]
        by_cases hx1 : s ≤ x <;> by_cases hx2 : x ≤ e
        · have h3 : ¬ (e + 1 ≤ x) := by omega
          simp [Iv.mem, hh, h1, hx1, hx2, h3]
        · have h3 : e + 1 ≤ x := by omega
          simp [Iv.mem, hh, h1, hx1, hx2, h3]
        · have h3 : ¬ (e + 1 ≤ x) := by omega
          simp [Iv.mem, hh, h1, hx1, hx2, h3]
        · omega

/-- ③ 이웃한 줄의 경계값이 같고 정확히 한쪽만 닫혔으며, 마지막 줄만 위 경계가 없다. -/
def oneSided : List Bracket → Bool
  | [] => true
  | [b] => b.hi == none
  | a :: b :: rest => a.hi == some b.lo && (a.hiIncl != b.loIncl) && oneSided (b :: rest)

/-- 표가 다루기 시작하는 금액(첫 줄 정수 구간의 아래 끝). 0이 아니면 그 아래 금액은 표 밖이다
(예: 「5천만원 이상」부터 시작하는 지급률 표). -/
def startOf : List Bracket → Nat
  | [] => 0
  | b :: _ => b.iv.lo

/-- 표가 바른 꼴이다: 경계가 한쪽으로만 닫힘(③), 시작 금액부터 정수 구간이 빈틈·겹침 없이 끝까지(①②). -/
def wf (rows : List Bracket) : Bool :=
  oneSided rows && ivChain (startOf rows) (rows.map Bracket.iv)

/-- ①② `wf`인 표에서는 시작 금액 이상의 모든 금액이 정확히 한 구간에 들고, 그 아래 금액은 어느 구간에도 없다. -/
theorem wf_exactlyOne {rows : List Bracket} (h : wf rows = true) (x : Nat) :
    ivCount (rows.map Bracket.iv) x = if startOf rows ≤ x then 1 else 0 := by
  simp only [wf, Bool.and_eq_true] at h
  exact ivCount_chain _ _ x h.2

/-- ①② 0에서 시작하는 `wf` 표에서는 모든 금액이 정확히 한 구간에 든다. -/
theorem wf_zero_exactlyOne {rows : List Bracket} (h : wf rows = true) (hz : startOf rows = 0) (x : Nat) :
    ivCount (rows.map Bracket.iv) x = 1 := by
  rw [wf_exactlyOne h x, hz]
  simp

/-- 줄 식으로 계산한 세액: 누적 세액 + (금액 − 기준 금액) × 세율(원 미만 버림). -/
def Bracket.taxAt (b : Bracket) (x : Nat) : Nat := b.base + b.rate.apply (x - b.anchor)

/-- ④ 이웃한 두 줄의 경계값 `h`에서 앞 줄 식과 뒤 줄 식이 같은 세액을 주고, 두 식 모두 원 단위로 나누어떨어진다. -/
def joinAt (a b : Bracket) (h : Nat) : Bool :=
  a.rate.exactOn (h - a.anchor) && b.rate.exactOn (h - b.anchor) && a.taxAt h == b.taxAt h

/-- ④ 이웃한 줄마다 경계에서 이어진다. -/
def contOk : List Bracket → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest =>
      (match a.hi with
       | none => false
       | some h => joinAt a b h)
      && contOk (b :: rest)

/-- ④ 모든 이웃 줄이 경계에서 이어진다(첫 줄의 누적 세액·최소 금액은 따지지 않는다: 「5만원 이하 1만원」 같은
최소 지급액 줄이 있는 표가 있다). -/
def cont (rows : List Bracket) : Bool := !rows.isEmpty && contOk rows

/-- ④의 뜻: 이어진 두 줄은 경계값에서 같은 세액을 준다. -/
theorem cont_boundary {a b : Bracket} {rest : List Bracket} {h : Nat}
    (hc : contOk (a :: b :: rest) = true) (hh : a.hi = some h) :
    a.taxAt h = b.taxAt h := by
  simp only [contOk, hh, joinAt, Bool.and_eq_true, beq_iff_eq] at hc
  exact hc.1.2

/-- 「○○원을 초과하는 금액」 꼴 줄(기준 금액 = 아래 경계)은 아래 경계에서 누적 세액을 준다. -/
theorem taxAt_lo (b : Bracket) (h : b.anchor = b.lo) : b.taxAt b.lo = b.base := by
  simp [Bracket.taxAt, Ratio.apply, h]

/-- ④가 처음 어긋난 줄: (뒤 줄 번호, 뒤 줄 식의 경계 세액, 앞 줄 식의 경계 세액). 나누어떨어지지 않으면 버린 값. -/
def contBad : Nat → List Bracket → Option (Nat × Nat × Nat)
  | _, [] => none
  | _, [_] => none
  | i, a :: b :: rest =>
      match a.hi with
      | none => some (i + 1, b.base, 0)
      | some h =>
        if joinAt a b h then contBad (i + 1) (b :: rest)
        else some (i + 1, b.taxAt h, a.taxAt h)

/-- ⑤ 두 표가 같은 경계를 쓰고, `u`의 세율·누적액·기준 금액이 `t`의 `k`분의 1·같음 관계다
(예: 지방소득세 = 소득세의 10분의 1). -/
def rowScaled (k : Nat) (a b : Bracket) : Bool :=
  a.lo == b.lo && a.loIncl == b.loIncl && a.hi == b.hi && a.hiIncl == b.hiIncl && a.anchor == b.anchor &&
  b.base * k == a.base && b.rate.num * a.rate.den * k == a.rate.num * b.rate.den

def scaledEq (k : Nat) : List Bracket → List Bracket → Bool
  | [], [] => true
  | a :: as, b :: bs => rowScaled k a b && scaledEq k as bs
  | _, _ => false

/-- ⑤가 처음 어긋난 줄 번호(0부터). -/
def scaledBad (k : Nat) : Nat → List Bracket → List Bracket → Option Nat
  | _, [], [] => none
  | i, a :: as, b :: bs => if rowScaled k a b then scaledBad k (i + 1) as bs else some i
  | i, _, _ => some i

/-- 세율 칸에 「○○원을 초과하는 금액」이 적힌 줄은 그 ○○이 줄의 아래 경계와 같다(같은 줄 두 칸의 숫자 맞대기). -/
def anchorsOk (rows : List Bracket) : Bool := rows.all (fun b => !b.anchorStated || b.anchor == b.lo)

/-- 세율이 줄마다 줄지 않는다(누진). 두 분수 비교는 곱셈으로 한다. 고정 금액 줄(세율 0)은 건너뛰지 않으므로
그런 표는 이 확인의 대상이 아니다. -/
def ratesMono : List Bracket → Bool
  | [] => true
  | [_] => true
  | a :: b :: rest => decide (a.rate.num * b.rate.den ≤ b.rate.num * a.rate.den) && ratesMono (b :: rest)

end TaxCus
