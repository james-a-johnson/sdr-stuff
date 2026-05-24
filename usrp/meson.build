project('usrp', 'cpp', default_options : ['cpp_std=c++23'])
uhd = dependency('uhd')
includes = include_directories('include')
executable('usrp', 'src/main.cpp', 'src/configure.cpp', 'src/socket.cpp', dependencies : uhd, include_directories : includes)
