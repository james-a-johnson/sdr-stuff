#pragma once

#include <uhd/types/device_addr.hpp>
#include <uhd/usrp/multi_usrp.hpp>
#include <uhd/stream.hpp>

struct UsrpSdr {
    uhd::usrp::multi_usrp::sptr usrp;
    uhd::rx_streamer::sptr stream;
};

UsrpSdr configure(const uhd::device_addr_t& addr, unsigned long long freq, unsigned long long sample_rate);
