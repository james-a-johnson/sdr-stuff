#include "configure.hpp"
#include <uhd/types/tune_request.hpp>
#include <uhd/usrp/multi_usrp.hpp>
#include <iostream>

UsrpSdr configure(const uhd::device_addr_t &addr,
                                 unsigned long long freq,
                                 unsigned long long sample_rate) {
    auto rx_freq = uhd::tune_request_t(freq);
    auto stream_args = uhd::stream_args_t("fc32", "sc16");
    auto usrp = uhd::usrp::multi_usrp::make(addr);
    usrp->set_rx_subdev_spec(std::string("A:A"), 0);
    usrp->set_rx_antenna("TX/RX");
    usrp->set_rx_gain(45.0);
    usrp->set_clock_source("internal");
    auto res = usrp->set_rx_freq(rx_freq);
    std::cout << "Actual rx frequency: " << res.actual_rf_freq << "\n";
    usrp->set_rx_rate(sample_rate);
    auto stream = usrp->get_rx_stream(stream_args);

    return UsrpSdr{usrp, stream};
}
