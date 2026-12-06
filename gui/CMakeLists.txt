cmake_minimum_required(VERSION 3.16)
project(autocaps-gui VERSION 0.2.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

if(WIN32)
    find_package(Qt6 REQUIRED COMPONENTS Widgets Network Svg SvgWidgets)
else()
    find_package(Qt6 REQUIRED COMPONENTS Widgets DBus Network Svg SvgWidgets)
endif()

include(GNUInstallDirs)

set(AUTOCAPS_GUI_SOURCES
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

if(WIN32)
    add_executable(autocaps-gui WIN32 ${AUTOCAPS_GUI_SOURCES} src/app.rc)
    target_link_libraries(autocaps-gui PRIVATE
        Qt6::Widgets
        Qt6::Network
        Qt6::Svg
        Qt6::SvgWidgets
    )
else()
    add_executable(autocaps-gui ${AUTOCAPS_GUI_SOURCES})
    target_link_libraries(autocaps-gui PRIVATE
        Qt6::Widgets
        Qt6::DBus
        Qt6::Network
        Qt6::Svg
        Qt6::SvgWidgets
    )
endif()

install(TARGETS autocaps-gui RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR})
