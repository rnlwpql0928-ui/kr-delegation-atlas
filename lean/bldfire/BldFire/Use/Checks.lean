import BldFire.Use.Tables

/-!
# 용도 표 검사 결과(F1 ①②③, F2)

용도마다 세 가지를 `decide`로 계산해 정리로 남긴다.

- `…_b`: 건축법 시행령 별표 1 안에서 그 용도가 모든 바닥면적(·입력 칸)에 대해 분류 하나로만 가는가(빠진 칸·
  다른 분류로의 겹침 없음, 경계 닫힘 포함). 참이면 `UseCase.bTiles_sound`로 모든 경우의 정리가 된다.
- `…_f`: 소방시설법 시행령 별표 2 안에서 같은 것.
- `…_agree`: 두 표가 같은 분류(대응표 `bmap`)로 보내는가.

거짓인 것은 「불일치 후보」다. 후보마다 반례 경우를 하나 들어 두 표의 분류를 `decide`로 보인다(`…_w`).
이 모듈은 결론을 내리지 않는다. 반례는 「원문 글자대로 옮긴 두 칸이 이 값에서 다른 분류를 낸다」는 사실만 보인다.
-/

namespace BldFire.Use.Checks
open BldFire BldFire.Use

/-! ## 두 표가 같은 분류로 보내는 용도(모든 경우 증명) -/

theorem retail_b : retail.bTiles = true := by decide +kernel
theorem retail_f : retail.fTiles = true := by decide +kernel
theorem retail_agree : retail.agrees bmap = true := by decide +kernel

theorem snackbar_b : snackbar.bTiles = true := by decide +kernel
theorem snackbar_f : snackbar.fTiles = true := by decide +kernel
theorem snackbar_agree : snackbar.agrees bmap = true := by decide +kernel

theorem office_b : office.bTiles = true := by decide +kernel
theorem office_f : office.fTiles = true := by decide +kernel
theorem office_agree : office.agrees bmap = true := by decide +kernel

theorem dojang_b : dojang.bTiles = true := by decide +kernel
theorem dojang_f : dojang.fTiles = true := by decide +kernel
theorem dojang_agree : dojang.agrees bmap = true := by decide +kernel

theorem gym_b : gym.bTiles = true := by decide +kernel
theorem gym_f : gym.fTiles = true := by decide +kernel
theorem gym_agree : gym.agrees bmap = true := by decide +kernel

theorem academy_b : academy.bTiles = true := by decide +kernel
theorem academy_f : academy.fTiles = true := by decide +kernel
theorem academy_agree : academy.agrees bmap = true := by decide +kernel

theorem gosiwon_b : gosiwon.bTiles = true := by decide +kernel
theorem gosiwon_f : gosiwon.fTiles = true := by decide +kernel
theorem gosiwon_agree : gosiwon.agrees bmap = true := by decide +kernel

theorem danran_b : danran.bTiles = true := by decide +kernel
theorem danran_f : danran.fTiles = true := by decide +kernel
theorem danran_agree : danran.agrees bmap = true := by decide +kernel

theorem vet_b : vet.bTiles = true := by decide +kernel
theorem vet_f : vet.fTiles = true := by decide +kernel
theorem vet_agree : vet.agrees bmap = true := by decide +kernel

theorem game_b : game.bTiles = true := by decide +kernel
theorem game_f : game.fTiles = true := by decide +kernel
theorem game_agree : game.agrees bmap = true := by decide +kernel

theorem seats_b : seats.bTiles = true := by decide +kernel
theorem seats_f : seats.fTiles = true := by decide +kernel
theorem seats_agree : seats.agrees bmap = true := by decide +kernel

theorem pharmacy_b : pharmacy.bTiles = true := by decide +kernel
theorem pharmacy_f : pharmacy.fTiles = true := by decide +kernel
theorem pharmacy_agree : pharmacy.agrees bmap = true := by decide +kernel

theorem karaoke_agree : karaoke.agrees bmap = true := by decide +kernel
theorem massage_agree : massage.agrees bmap = true := by decide +kernel

/-- 예: 사무소는 모든 바닥면적에서 건축 쪽 분류가 정확히 하나다(∀ 정리). -/
theorem office_b_all (e : Env) : oneClass office.bcls (sig office.bconds e) = true :=
  office.bTiles_sound office_b e

/-! ## 후보 A: 같은 용도, 두 표가 다른 분류(F2 어긋남) -/

theorem performance_b : performance.bTiles = true := by decide +kernel
theorem performance_f : performance.fTiles = true := by decide +kernel
theorem performance_agree : performance.agrees bmap = false := by decide +kernel
/-- 바닥면적 합계 300㎡: 건축 제2종 근린생활시설, 소방 문화 및 집회시설. -/
theorem performance_w : performance.bAt ⟨[300], []⟩ = [B_GEUN2] ∧ performance.fAt ⟨[300], []⟩ = [F_CULT] := by decide +kernel

theorem religious_b : religious.bTiles = true := by decide +kernel
theorem religious_f : religious.fTiles = true := by decide +kernel
theorem religious_agree : religious.agrees bmap = false := by decide +kernel
/-- 바닥면적 합계 300㎡: 건축 제2종 근린생활시설, 소방 종교시설. -/
theorem religious_w : religious.bAt ⟨[300], []⟩ = [B_GEUN2] ∧ religious.fAt ⟨[300], []⟩ = [F_REL] := by decide +kernel

theorem bookstore_b : bookstore.bTiles = true := by decide +kernel
theorem bookstore_f : bookstore.fTiles = true := by decide +kernel
theorem bookstore_agree : bookstore.agrees bmap = false := by decide +kernel
/-- 바닥면적 합계 1천㎡: 건축 제2종 근린생활시설(서점), 소방 판매시설(상점). -/
theorem bookstore_w : bookstore.bAt ⟨[1000], []⟩ = [B_GEUN2] ∧ bookstore.fAt ⟨[1000], []⟩ = [F_SALE] := by decide +kernel

theorem vocational_b : vocational.bTiles = true := by decide +kernel
theorem vocational_f : vocational.fTiles = true := by decide +kernel
theorem vocational_agree : vocational.agrees bmap = false := by decide +kernel
/-- 바닥면적 합계 100㎡: 건축 제2종 근린생활시설, 소방 교육연구시설. -/
theorem vocational_w : vocational.bAt ⟨[100], []⟩ = [B_GEUN2] ∧ vocational.fAt ⟨[100], []⟩ = [F_EDU] := by decide +kernel

theorem factoryShop_b : factoryShop.bTiles = true := by decide +kernel
theorem factoryShop_f : factoryShop.fTiles = true := by decide +kernel
theorem factoryShop_agree : factoryShop.agrees bmap = false := by decide +kernel
/-- 바닥면적 합계 100㎡, 배출시설 허가·신고 대상(칸 0 거짓)이고 폐수 전량 위탁처리(칸 1 참):
건축 제2종 근린생활시설, 소방 공장. -/
theorem factoryShop_w :
    factoryShop.bAt ⟨[100], [false, true]⟩ = [B_GEUN2] ∧ factoryShop.fAt ⟨[100], [false, true]⟩ = [F_FACT] := by decide +kernel

theorem policeBox_b : policeBox.bTiles = true := by decide +kernel
theorem policeBox_f : policeBox.fTiles = true := by decide +kernel
theorem policeBox_agree : policeBox.agrees bmap = false := by decide +kernel
/-- 바닥면적 합계 100㎡: 건축 제1종 근린생활시설, 소방 업무시설. -/
theorem policeBox_w : policeBox.bAt ⟨[100], []⟩ = [B_GEUN1] ∧ policeBox.fAt ⟨[100], []⟩ = [F_OFFICE] := by decide +kernel

theorem villageHall_agree : villageHall.agrees bmap = false := by decide +kernel
theorem villageHall_w : villageHall.bAt ⟨[], []⟩ = [B_GEUN1] ∧ villageHall.fAt ⟨[], []⟩ = [F_OFFICE] := by decide +kernel

theorem utility_agree : utility.agrees bmap = false := by decide +kernel
theorem utility_w : utility.bAt ⟨[], []⟩ = [B_GEUN1] ∧ utility.fAt ⟨[], []⟩ = [F_OFFICE] := by decide +kernel

theorem shelterToilet_agree : shelterToilet.agrees bmap = false := by decide +kernel
theorem shelterToilet_w : shelterToilet.bAt ⟨[], []⟩ = [B_GEUN1] ∧ shelterToilet.fAt ⟨[], []⟩ = [F_OFFICE] := by decide +kernel

theorem housing_b : housing.bTiles = true := by decide +kernel
theorem housing_f : housing.fTiles = true := by decide +kernel
theorem housing_agree : housing.agrees bmap = false := by decide +kernel
/-- 주택 층수 3개 층, 1개 동 바닥면적 합계 700㎡: 건축 다세대주택, 소방 연립주택. -/
theorem housing_w : housing.bAt ⟨[3, 700], []⟩ = [B_MULTI] ∧ housing.fAt ⟨[3, 700], []⟩ = [F_ROW] := by decide +kernel

/-- 소방 별표 2의 연립·다세대 칸은 건축법 시행령 별표 1의 2023-09-12판 칸과 모든 경우에 같은 분류를 낸다(∀ 증명).
지금 판(`housing_agree = false`)과의 차이는 건축법 쪽 문턱이 660㎡(초과/이하)에서 1천㎡(이상/미만)로 바뀐 데서 온다. -/
theorem housing2023_agree : housing2023.agrees bmap = true := by decide +kernel
theorem housing2023_b : housing2023.bTiles = true := by decide +kernel

/-! ## 후보 B: 한 표 안 빈칸(이름이 적힌 칸으로는 분류가 안 나는 값) -/

theorem carDealer_b : carDealer.bTiles = false := by decide +kernel
theorem carDealer_f : carDealer.fTiles = false := by decide +kernel
/-- 바닥면적 합계 1천㎡ 자동차영업소: 두 표 모두 이름이 적힌 칸이 없다. -/
theorem carDealer_w : carDealer.bAt ⟨[1000], []⟩ = [] ∧ carDealer.fAt ⟨[1000], []⟩ = [] := by decide +kernel

theorem vrExperience_b : vrExperience.bTiles = false := by decide +kernel
theorem vrExperience_w : vrExperience.bAt ⟨[500], []⟩ = [] := by decide +kernel

theorem sharedStorage_b : sharedStorage.bTiles = true := by decide +kernel
theorem sharedStorage_f : sharedStorage.fTiles = true := by decide +kernel
/-- 바닥면적 합계 1천㎡ 공유보관시설: 건축 별표 1 제18호 창고시설 머리말(제2종 근린생활시설 제외) + 가. 창고(물품저장시설)로 분류된다. -/
theorem sharedStorage_b_1000 : sharedStorage.bAt ⟨[1000], []⟩ = [B_WAREHOUSE] := by decide +kernel
/-- 공유보관시설은 소방 별표 2 근린생활시설 칸에 명시가 없고 16. 창고시설 머리말에도 근린생활시설 제외 단서가 없어 1천㎡ 미만에서 분류가 갈린다. -/
theorem sharedStorage_agree : sharedStorage.agrees bmap = false := by decide +kernel
theorem sharedStorage_w : sharedStorage.bAt ⟨[500], []⟩ = [B_GEUN2] ∧ sharedStorage.fAt ⟨[500], []⟩ = [F_WAREHOUSE] := by decide +kernel

theorem orderDelivery_b : orderDelivery.bTiles = true := by decide +kernel
theorem orderDelivery_f : orderDelivery.fTiles = true := by decide +kernel
/-- 바닥면적 합계 500㎡(물류창고업 등록 대상, 칸 0 참) 주문배송시설: 건축 별표 1 제18호 창고시설 머리말(제2종 근린생활시설 제외) + 라. 집배송 시설로 분류된다. -/
theorem orderDelivery_b_500 : orderDelivery.bAt ⟨[500], [true]⟩ = [B_WAREHOUSE] := by decide +kernel
/-- 물류창고업 등록 비대상(칸 0 거짓) 주문배송시설은 500㎡ 미만이어도 4.머 괄호 요건 미충족으로 건축 18.라 창고시설로 분류되어 소방 16.가와 일치한다. -/
theorem orderDelivery_b_unreg :
    orderDelivery.bAt ⟨[200], [false]⟩ = [B_WAREHOUSE] ∧ orderDelivery.fAt ⟨[200], [false]⟩ = [F_WAREHOUSE] := by decide +kernel
/-- 물류창고업 등록 대상(칸 0 참)이고 500㎡ 미만인 주문배송시설은 소방 별표 2 근린생활시설 칸 명시가 없고 16. 창고시설 머리말에도 근린생활시설 제외 단서가 없어 건축 4.머(제2종 근린생활시설) 대 소방 16.가(창고시설)로 분류가 갈린다. -/
theorem orderDelivery_agree : orderDelivery.agrees bmap = false := by decide +kernel
theorem orderDelivery_w :
    orderDelivery.bAt ⟨[200], [true]⟩ = [B_GEUN2] ∧ orderDelivery.fAt ⟨[200], [true]⟩ = [F_WAREHOUSE] := by decide +kernel

/-! ## 후보 C: 한쪽 표에만 이름이 있는 용도(소방 별표 2에 칸 없음) -/

theorem vrExperience_f : vrExperience.f = [] := rfl
theorem evCharger_f : evCharger.f = [] := rfl
theorem camping_f : camping.f = [] := rfl

theorem evCharger_b : evCharger.bTiles = true := by decide +kernel
theorem camping_b : camping.bTiles = true := by decide +kernel

end BldFire.Use.Checks
