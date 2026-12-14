import Housing.Core.Bracket

/-!
# 재건축초과이익 환수에 관한 법률 제12조 — 부과율

@source doc=재건축초과이익 환수에 관한 법률 제12조 law_id=(legalize-kr 머리 칸) file=kr/재건축초과이익환수에관한법률/법률.md lines=140-149 via=legalize-kr(법제처 원문 사본) fetched=2026-12-11T00:45+09:00

원문(조합원 1인당 평균이익 구간):

1. 8천만원 이하 : 면제
2. 8천만원 초과 1억3천만원 이하 : 8천만원을 초과하는 금액의 100분의 10 × 조합원수
3. 1억3천만원 초과 1억8천만원 이하 : 500만원 × 조합원수 + 1억3천만원을 초과하는 금액의 100분의 20 × 조합원수
4. 1억8천만원 초과 2억3천만원 이하 : 1천500만원 × 조합원수 + 1억8천만원을 초과하는 금액의 100분의 30 × 조합원수
5. 2억3천만원 초과 2억8천만원 이하 : 3천만원 × 조합원수 + 2억3천만원을 초과하는 금액의 100분의 40 × 조합원수
6. 2억8천만원 초과 : 5천만원 × 조합원수 + 2억8천만원을 초과하는 금액의 100분의 50 × 조합원수

옮긴 꼴: 조합원 1인 몫(`× 조합원수`를 뺀 값). 원 미만은 버렸다(원문에 없음, 옮긴이 가정).

이 모듈이 증명하는 것:
1. 여섯 구간이 모든 평균이익을 빈틈·겹침 없이 나눈다(「이하」·「초과」 짝, `charge_tiles`).
2. 구간마다 「N원을 초과하는 금액」의 N이 그 구간 아래 문턱(「N원 초과」)과 같은 수다(`starts_match`).
3. 구간마다 앞에 붙은 고정 금액(500만·1천500만·3천만·5천만원)이 앞 구간을 끝까지 적용한 값과 같다(`bases_meet`).
4. 그래서 1인 몫 부담금은 평균이익이 커질 때 줄지 않는다(`charge_mono`, 모든 금액).
-/

namespace Housing.Reconstruction

open Housing

/-- 제12조 한 호: 구간(원문 비교말), 고정 금액, 「N원을 초과하는 금액」의 N, 100분의 몇. -/
structure Step where
  cond : Cond
  base : Nat
  start : Nat
  pct : Nat
  deriving Repr

/-- 제12조 제1호~제6호. 제1호(면제)는 고정 금액 0·비율 0으로 적는다. -/
def steps : List Step :=
  [ ⟨[(.le, 80000000)], 0, 0, 0⟩,
    ⟨[(.gt, 80000000), (.le, 130000000)], 0, 80000000, 10⟩,
    ⟨[(.gt, 130000000), (.le, 180000000)], 5000000, 130000000, 20⟩,
    ⟨[(.gt, 180000000), (.le, 230000000)], 15000000, 180000000, 30⟩,
    ⟨[(.gt, 230000000), (.le, 280000000)], 30000000, 230000000, 40⟩,
    ⟨[(.gt, 280000000)], 50000000, 280000000, 50⟩ ]

/-- 1. 빈틈·겹침 없음. -/
theorem charge_tiles : Cond.tiles (steps.map Step.cond) = true := by decide

theorem charge_exactly_one (p : Nat) :
    ((steps.map Step.cond).filter (fun c => Cond.holds c p)).length = 1 :=
  Cond.tiles_exactly_one _ charge_tiles p

/-- 구간의 「초과」 문턱(없으면 `none`). -/
def Step.gtBound (s : Step) : Option Nat :=
  (s.cond.find? (fun p => p.1 == .gt)).map Prod.snd

/-- 구간의 「이하」 문턱(없으면 `none`). -/
def Step.leBound (s : Step) : Option Nat :=
  (s.cond.find? (fun p => p.1 == .le)).map Prod.snd

/-- 2. 「N원 초과」 구간이면 「N원을 초과하는 금액」의 N이 같다. -/
def startsMatch : List Step → Bool
  | [] => true
  | s :: rest =>
    (match s.gtBound with
     | some t => s.start == t
     | none => true) && startsMatch rest

theorem starts_match : startsMatch steps = true := by decide

/-- 3. 다음 구간의 고정 금액 = 이 구간 고정 금액 + (이 구간 「이하」 문턱 − 시작 금액) × 비율 / 100. -/
def basesMeet : List Step → Bool
  | [] => true
  | [_] => true
  | s :: t :: rest =>
    (match s.leBound with
     | some b => t.base == s.base + (b - s.start) * s.pct / 100
     | none => false) && basesMeet (t :: rest)

theorem bases_meet : basesMeet steps = true := by decide

/-- 1인 몫 부담금(원 미만 버림). -/
def Step.charge (s : Step) (p : Nat) : Nat := s.base + (p - s.start) * s.pct / 100

/-- 평균이익 `p`가 걸린 첫 구간의 1인 몫. -/
def chargeOf : List Step → Nat → Nat
  | [], _ => 0
  | s :: rest, p => if Cond.holds s.cond p then s.charge p else chargeOf rest p

/-- 증명용: 「이하」 문턱만 차례로 묻는 꼴(`charge_eq_chain`이 모든 금액에서 같음을 보임). -/
def chargeChain (p : Nat) : Nat :=
  if p ≤ 80000000 then 0
  else if p ≤ 130000000 then (p - 80000000) * 10 / 100
  else if p ≤ 180000000 then 5000000 + (p - 130000000) * 20 / 100
  else if p ≤ 230000000 then 15000000 + (p - 180000000) * 30 / 100
  else if p ≤ 280000000 then 30000000 + (p - 230000000) * 40 / 100
  else 50000000 + (p - 280000000) * 50 / 100

theorem charge_eq_chain (p : Nat) : chargeOf steps p = chargeChain p := by
  unfold chargeChain
  by_cases h1 : p ≤ 80000000
  · simp [chargeOf, steps, Step.charge, Cond.holds, Cmp.holds, h1]
  have g1 : 80000000 < p := by omega
  by_cases h2 : p ≤ 130000000
  · simp [chargeOf, steps, Step.charge, Cond.holds, Cmp.holds, h1, g1, h2]
  have g2 : 130000000 < p := by omega
  by_cases h3 : p ≤ 180000000
  · simp [chargeOf, steps, Step.charge, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3]
  have g3 : 180000000 < p := by omega
  by_cases h4 : p ≤ 230000000
  · simp [chargeOf, steps, Step.charge, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3, g3, h4]
  have g4 : 230000000 < p := by omega
  by_cases h5 : p ≤ 280000000
  · simp [chargeOf, steps, Step.charge, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3, g3, h4, g4, h5]
  have g5 : 280000000 < p := by omega
  simp [chargeOf, steps, Step.charge, Cond.holds, Cmp.holds, h1, g1, h2, g2, h3, g3, h4, g4, h5, g5]

private theorem mono_of_step (f : Nat → Nat) (hstep : ∀ n, f n ≤ f (n + 1)) (x y : Nat)
    (h : x ≤ y) : f x ≤ f y := by
  induction h with
  | refl => exact Nat.le_refl _
  | step _ ih => exact Nat.le_trans ih (hstep _)

private theorem chargeChain_step (n : Nat) : chargeChain n ≤ chargeChain (n + 1) := by
  unfold chargeChain
  by_cases h1 : n + 1 ≤ 80000000
  · have h0 : n ≤ 80000000 := by omega
    simp only [h0, h1, ↓reduceIte]; omega
  by_cases e1 : n ≤ 80000000
  · have : n = 80000000 := by omega
    subst this; decide
  by_cases h2 : n + 1 ≤ 130000000
  · have h0 : n ≤ 130000000 := by omega
    simp only [e1, h1, h0, h2, ↓reduceIte]; omega
  by_cases e2 : n ≤ 130000000
  · have : n = 130000000 := by omega
    subst this; decide
  by_cases h3 : n + 1 ≤ 180000000
  · have h0 : n ≤ 180000000 := by omega
    simp only [e1, h1, e2, h2, h0, h3, ↓reduceIte]; omega
  by_cases e3 : n ≤ 180000000
  · have : n = 180000000 := by omega
    subst this; decide
  by_cases h4 : n + 1 ≤ 230000000
  · have h0 : n ≤ 230000000 := by omega
    simp only [e1, h1, e2, h2, e3, h3, h0, h4, ↓reduceIte]; omega
  by_cases e4 : n ≤ 230000000
  · have : n = 230000000 := by omega
    subst this; decide
  by_cases h5 : n + 1 ≤ 280000000
  · have h0 : n ≤ 280000000 := by omega
    simp only [e1, h1, e2, h2, e3, h3, e4, h4, h0, h5, ↓reduceIte]; omega
  by_cases e5 : n ≤ 280000000
  · have : n = 280000000 := by omega
    subst this; decide
  simp only [e1, h1, e2, h2, e3, h3, e4, h4, e5, h5, ↓reduceIte]; omega

theorem chargeChain_mono (p q : Nat) (h : p ≤ q) : chargeChain p ≤ chargeChain q :=
  mono_of_step chargeChain chargeChain_step p q h

/-- 4. 1인 몫 부담금은 평균이익이 커질 때 줄지 않는다. -/
theorem charge_mono (p q : Nat) (h : p ≤ q) : chargeOf steps p ≤ chargeOf steps q := by
  rw [charge_eq_chain, charge_eq_chain]
  exact chargeChain_mono p q h

/-- 예: 평균이익 1억3천만원 → 500만원(제3호 고정 금액과 같음, 경계에서 이어짐). -/
example : chargeOf steps 130000000 = 5000000 ∧ chargeOf steps 130000001 = 5000000 := by decide

/-- 예: 평균이익 8천만원 → 면제(0). -/
example : chargeOf steps 80000000 = 0 := by decide

end Housing.Reconstruction
