cmake_minimum_required(VERSION 3.27)
project(exact_asteroid_native_pair LANGUAGES CXX)
find_package(Qt6 6.10 REQUIRED COMPONENTS Gui Quick Qml Test)
set(CMAKE_AUTOMOC ON)
add_executable(exact-asteroid-native-pair main.cpp)
target_compile_features(exact-asteroid-native-pair PRIVATE cxx_std_17)
target_link_libraries(exact-asteroid-native-pair PRIVATE Qt6::Gui Qt6::Quick Qt6::Qml Qt6::Test)
get_filename_component(root "${CMAKE_CURRENT_SOURCE_DIR}/../.." ABSOLUTE)
qt_add_resources(exact-asteroid-native-pair "pair" PREFIX "/" BASE "${root}"
    FILES "${CMAKE_CURRENT_SOURCE_DIR}/ExactNativePair.qml" "${CMAKE_CURRENT_SOURCE_DIR}/ExactReferenceGrid.qml"
          "${root}/pairs/ExactReferenceList.qml"
          "${root}/ExactActionRow.qml" "${root}/ExactCommandRow.qml" "${root}/ExactSwitchRow.qml")
