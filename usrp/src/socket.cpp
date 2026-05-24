#include "socket.hpp"
#include "sys/socket.h"
#include <cerrno>
#include <unistd.h>

Socket::Socket(int fd) : fd(fd) {}

Socket::Socket(Socket &&other) {
  this->fd = other.fd;
  other.fd = -1;
}

Socket &Socket::operator=(Socket &&other) {
  this->fd = other.fd;
  other.fd = -1;

  return *this;
}

Socket::~Socket() {
  close(this->fd);
}

ssize_t Socket::write(const std::span<uint8_t> data) {
  ssize_t res = -1;
  res = send(this->fd, data.data(), data.size(), 0);
  return res;
}

ssize_t Socket::read(std::span<uint8_t> data) {
  ssize_t res = -1;
  res = recv(this->fd, data.data(), data.size(), 0);
  return res;
}

int Socket::connect(const sockaddr_in *addr) {
    int res = -1;
    res = ::connect(this->fd, (const struct sockaddr*)addr, sizeof(struct sockaddr_in));
    return res;
}

std::expected<Socket, int> create_tcp_socket(void) {
  int fd = socket(AF_INET, SOCK_STREAM, 0);
  if (fd < 0) {
    return std::unexpected(errno);
  }
  auto sock = Socket(fd);
  return sock;
}

std::expected<Socket, int> create_udp_socket(void) {
    int fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (fd < 0) {
        return std::unexpected(errno);
    }
    auto sock = Socket(fd);
    return sock;
}
