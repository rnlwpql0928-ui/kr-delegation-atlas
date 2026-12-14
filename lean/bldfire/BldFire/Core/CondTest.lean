import BldFire.Core.Cond

/-!
# 조건 엔진 시험

- 맞는 표: 공동주택(층수 잣대 0, 바닥면적 합계 잣대 1) 「5개 층 이상 → 아파트」「1천 이상·4개 층 이하 → 연립」
  「1천 미만·4개 층 이하 → 다세대」는 모든 경우에 정확히 하나다.
- 깨진 표(일부러): 연립을 「1천 초과」로 바꾸면 1천에서 빈다. 검사가 거짓을 내고 반례를 준다.
- 입력 칸: 「창살이 있는」(칸 0) 조건이 든 표도 대표 경우로 다 따진다.
-/

namespace BldFire.CondTest
open BldFire

def apt : Cond := .atom ⟨0, .ge, 5⟩
def rowhouse : Cond := .and (.atom ⟨1, .ge, 1000⟩) (.atom ⟨0, .le, 4⟩)
def multiplex : Cond := .and (.atom ⟨1, .lt, 1000⟩) (.atom ⟨0, .le, 4⟩)

theorem housing_tiles : checkAll [apt, rowhouse, multiplex] exactlyOne = true := by decide +kernel

/-- 모든 경우에 정확히 하나(∀ — 격자가 아님). -/
theorem housing_exactly_one (e : Env) : exactlyOne (sig [apt, rowhouse, multiplex] e) = true :=
  checkAll_sound _ _ housing_tiles e

def rowhouseBroken : Cond := .and (.atom ⟨1, .gt, 1000⟩) (.atom ⟨0, .le, 4⟩)

theorem broken_fails : checkAll [apt, rowhouseBroken, multiplex] exactlyOne = false := by decide +kernel

/-- 반례: 층수 0, 바닥면적 합계 1000 — 어느 칸에도 들지 않는다. -/
theorem broken_witness :
    countTrue (sig [apt, rowhouseBroken, multiplex] ⟨[0, 1000], []⟩) = 0 := by decide +kernel

def withBars : Cond := .and (.atom ⟨0, .lt, 300⟩) (.flag 0)
def mid : Cond := .and (.atom ⟨0, .ge, 300⟩) (.atom ⟨0, .lt, 600⟩)
def big : Cond := .atom ⟨0, .ge, 600⟩

/-- 창살 없는 300㎡ 미만은 어느 칸에도 들지 않는다(빈칸이 입력 칸에 달림). -/
theorem bars_gap : checkAll [withBars, mid, big] atLeastOne = false := by decide +kernel
theorem bars_no_overlap : checkAll [withBars, mid, big] atMostOne = true := by decide +kernel

end BldFire.CondTest
