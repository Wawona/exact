cmake_minimum_required(VERSION 3.27)
project(exact_asteroid_native_lab LANGUAGES CXX)
find_package(Qt6 6.10 REQUIRED COMPONENTS Gui Quick Qml)
add_executable(exact-asteroid-native-lab main.cpp)
target_compile_features(exact-asteroid-native-lab PRIVATE cxx_std_17)
target_link_libraries(exact-asteroid-native-lab PRIVATE Qt6::Gui Qt6::Quick Qt6::Qml)
get_filename_component(asteroid_qml_root "${CMAKE_CURRENT_SOURCE_DIR}/.." ABSOLUTE)
qt_add_resources(exact-asteroid-native-lab "lab" PREFIX "/" BASE "${asteroid_qml_root}"
    FILES "${CMAKE_CURRENT_SOURCE_DIR}/main.qml"
          "${CMAKE_CURRENT_SOURCE_DIR}/../ExactActionRow.qml"
          "${CMAKE_CURRENT_SOURCE_DIR}/../ExactCommandRow.qml"
          "${CMAKE_CURRENT_SOURCE_DIR}/../ExactSwitchRow.qml")
install(TARGETS exact-asteroid-native-lab RUNTIME DESTINATION bin)
