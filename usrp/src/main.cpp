#include "socket.hpp"
#include "configure.hpp"
#include <atomic>
#include <complex>
#include <chrono>
#include <csignal>
#include <cstdlib>
#include <iostream>
#include <sys/socket.h>
#include <netinet/in.h>
#include <thread>
#include <uhd/device.hpp>
#include <uhd/stream.hpp>
#include <uhd/types/device_addr.hpp>
#include <uhd/types/metadata.hpp>
#include <uhd/types/stream_cmd.hpp>

int parse_address(const char *addr, struct sockaddr_in *out);
void loop(std::shared_ptr<uhd::rx_streamer> stream, Socket sock, std::atomic<bool> &exit);
void sigint(int);

static std::atomic<bool> exit_flag;

int main(int argc, char **argv) {
    struct sockaddr_in data_addr = { 0 };
    unsigned long long frequency = 0;
    unsigned long long sample_rate = 0;
    const char *name = "usrp";
    if (argc > 0) {
        name = argv[0];
    }
    if (argc < 4) {
        std::cout << "[USAGE] " << name << " <ADDRESS:PORT> [frequency] [sample rate]\n";
        return 1;
    }
    if (parse_address(argv[1], &data_addr)) {
        std::cout << "Failed to parse address: " << argv[1] << "\n";
        return 1;
    }
    frequency = strtoull(argv[2], nullptr, 10);
    sample_rate = strtoull(argv[3], nullptr, 10);
    auto devices = uhd::device::find(uhd::device_addr_t{});
    if (devices.size() < 1) {
        std::cout << "Couldn't find a USRP\n";
        return 1;
    }
    auto device = devices[0];
    auto configured_stream = configure(device, frequency, sample_rate);
    auto s = create_udp_socket();
    if (!s) {
        std::cout << "Failed to create UDP socket\n";
        return 1;
    }
    Socket sock = std::move(s.value());
    if (sock.connect(&data_addr)) {
        perror("Failed to connect socket");
        return 1;
    }
    exit_flag.store(false);
    signal(SIGINT, sigint);
    std::thread loop_thread(loop, std::move(configured_stream.stream), std::move(sock), std::ref(exit_flag));

    while (true) {
        if (exit_flag.load()) {
            break;
        }
        std::this_thread::sleep_for(std::chrono::duration<uint32_t, std::milli>(250));
    }

    loop_thread.join();

    return 0;
}

int parse_address(const char *addr, struct sockaddr_in *out) {
    unsigned char a, b, c, d;
    unsigned short port;
    memset(out, 0, sizeof(struct sockaddr_in));
    out->sin_family = AF_INET;
    int parsed = sscanf(addr, "%hhu.%hhu.%hhu.%hhu:%hu", &a, &b, &c, &d, &port);
    if (parsed != 5) {
        return 1;
    }
    out->sin_port = htons(port);
    uint32_t address = (a << 24) | (b << 16) | (c << 8) | d;
    out->sin_addr.s_addr = htonl(address);
    return 0;
}

void loop(uhd::rx_streamer::sptr stream, Socket sock, std::atomic<bool>& exit) {
    std::vector<std::complex<float>> samples(stream->get_max_num_samps());
    uhd::rx_metadata_t md {};
    auto cmd = uhd::stream_cmd_t(uhd::stream_cmd_t::stream_mode_t::STREAM_MODE_START_CONTINUOUS);
    cmd.stream_now = false;
    cmd.time_spec = uhd::time_spec_t(3.0);
    stream->issue_stream_cmd(cmd);
    while (!exit.load(std::memory_order_relaxed)) {
        auto samps = stream->recv(samples.data(), samples.size(), md, 0.5);
        if (samps == 0) {
            continue;
        }
        auto data = std::span((uint8_t*)samples.data(), samps * sizeof(std::complex<float>));
        sock.write(data);
    }
    return;
}

void sigint(int signo) {
    (void)signo;
    exit_flag.store(true, std::memory_order_relaxed);
}
