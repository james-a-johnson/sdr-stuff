#pragma once

#include <cstdint>
#include <expected>
#include <netinet/in.h>
#include <span>
#include <sys/types.h>

class Socket {
  int fd;
  Socket(int fd);

  friend std::expected<Socket, int> create_tcp_socket();
  friend std::expected<Socket, int> create_udp_socket();

public:
  ssize_t write(const std::span<uint8_t> data);
  ssize_t read(std::span<uint8_t> data);
  int connect(const sockaddr_in *addr);

  Socket(const Socket &other) = delete;
  Socket& operator=(const Socket &other) = delete;

  Socket(Socket&& other);
  Socket& operator=(Socket &&other);

  ~Socket();
};

std::expected<Socket, int> create_tcp_socket(void);
std::expected<Socket, int> create_udp_socket(void);
