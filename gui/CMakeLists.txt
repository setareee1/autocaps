cmake_minimum_required(VERSION 3.16)
project(autocaps-gui LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Widgets DBus Network Svg SvgWidgets)

include(GNUInstallDirs)

add_executable(autocaps-gui
    src/main.cpp
    src/MainWindow.cpp
    src/MainWindow.hpp
    src/DbusClient.cpp
    src/DbusClient.hpp
    src/ConfigManager.cpp
    src/ConfigManager.hpp
    src/I18n.hpp
    src/Theme.hpp
)

target_link_libraries(autocaps-gui PRIVATE
    Qt6::Widgets
    Qt6::DBus
    Qt6::Network
    Qt6::Svg
    Qt6::SvgWidgets
)

install(TARGETS autocaps-gui RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR})
