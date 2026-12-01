#[cfg(test)]
mod test {
    use crate::cli::command::Cli;
    use clap::Parser;

    #[allow(unused)]
    fn key_error(args: &[&str]) -> Option<String> {
        Cli::try_parse_from(["encr"].iter().chain(args))
            .err()
            .map(|error| error.render().to_string())
    }

    #[test]
    fn example_1() {
        /* encryptest 1e1 - encrypted test
        YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBKb1JUazd4eVI0Q0pBZ1NL
        RlBIdWNxUFliaTJUMzgwVVNQaTUwUXNXaEVBCmorY0w1MzllTXRnZmFOMldYRG5a
        a0pMOVU5MEV1dG1sSFM2T1FUZFJscGMKLT4gLCM+bi1ncmVhc2UgaSAmTS5UClk0
        cwotLS0gVGIwMExQL2pucU03UENMb2VxWjhhWnFlYTAyYjIrQjJxaVY2VmRBdU5x
        MArSQ6xluMMXpov+qQu4qQMU6Bo8TObu38e9ks2KeWOSa6yU2qN7KJgVTT5AYfrz
        U0Lm1iGpDS0PLmHit6d7HOvmC2qp067GoAMxXUWU919RXux8P2yBcbqo
        */
    }

    #[test]
    fn example_2() {
        /* encryptest 1e1 - encrypted test
        YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBFNjhLWlRIdGw3SERRUFpG
        VVd4VHhUV1NWQ1M5OWdZaCsrRjV1dHNqU3lrCm04T1BVQVBPNjNWRDZ3ODZ1NVZE
        Tmg0VE4rZGU4WG9sT1pWK3ZMbURZdVUKLT4gfWstZ3JlYXNlCnFycnB6djBSTXJj
        NG9Fem56aXRqSVdqOE1LN0l1V1BOTXZud3BOdDlmRjFiSnBnbwotLS0gRnQ2SzZB
        YWhKWnBoN293MlplRTVNQnhOTmlIa1dDQ0FKMktCOUNNUlpqOAoiV57SWlrWaGo/
        ONwGBCwvVt15TIUwNov24qnSY8UL+zIQF6xDigfFbSeD+B4IFxWx6uTnpy1vXB9V
        25IEWQnbs8Vuk0DebIqRMNdHS3X/2KzhfYlrb/ovVMr1IVGaXFPkuQ3i0+TJadhf
        9c+lUkKFM9b3/eLBUJw+4p2h8RzOc3Pnw/PfClvO9QpBuHW6nep4UPUghJX0qQnj
        MKC5OhXh5LBVFTYKU/Lg1a+4c+dJ6rDEyIvvvaLabLbnMPg0mm7q6q4iUY2Y4Ze3
        PvrVejprzqWsFf6OM5ey8QK8IaPzkufunJhi0IerHbD1honrHtByQau3Myl7LZ3X
        ODteyMkiPnBuXM5bC8vUmlnaL7Lf0qbDgc1S8s0fHDDJThZRf4kWKwm88ny/jw/p
        axAnyRRtg3O7VE3THNRviJYeLCTvyFv9Mvzd8ore85UepAIlcp5Wp5zRXNayqnLI
        dPU4S9CHTlSvel/6lB+5vfdByW2Q1UlK8wauICs1fG8rh0PtGTG59ENoQnaGrz0+
        jdZ93uNnglhXztnGZo4k0cfBc9ORak1dw9LaEh7wUj5bq6c5geaPFmZ9tpxf7FyA
        eosI8/VL99Mr+HIkJpEHN9sF+Uc6gnk0WScy6ClAXQMsGjtE4B5NSZiZ87RehNcy
        iOccWrDJWk14WCW2mX7qwhXU1RZVR6EulfioERPcFUxoFE5SmiR77CnbHgxq+9M6
        NSQN+3A=
        */
    }

    #[test]
    fn example_3() {
        /* encryptest 1e1 - encrypted test
        YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSArQUpFTEZFb1EvZGRiMXJI
        a050bnp5aWlSSUo1aGd1L014L0w1VEtYUkJJCml6V3BSK1J0RUlNNFZyRVBuYXZx
        bEF4MDBFTVY4dlprdWluV0V0NC91QUUKLT4gXWhgK1gtZ3JlYXNlIE4mTH5xCm9L
        dXJOS2drVzV1dzlHck5WOEdHbWs3WFYzQQotLS0gRk5yTWN3QUxpZ0VMUUxWWHFG
        VkxRUWIrSVVZcFNHcUpTNTZiRlhMUDZtTQrn5o2AOf2lTGJcI2S+AN2Zc0kpgx8q
        dF6QOgXaOFPIqEG7yUNOJMkM93oEG6VGF7QbdSWUZMfOVoOv5q40CerepCxS5gX2
        p3PR3PdUPVG1LMj0fHhBq5HTPz2Pdy5ZjV1Jd4OhcnZwy/pmPi0rYvjnK6YA+LpA
        hD2/7WziLsOmgKCu7/Gof2lnQd0kWueSxf6xSVaJoK5zwNU1vE/rvT17tQTczT8G
        HbFwVN4LWgHUziNC+dgNo37JsV5vuWzzOpvmPOhDDuDWD2xU32nKnTmLp0F/h4Z9
        7+/iiYswGW408RTgYhNjDl47UVmAXU+/qXi/WTpRxqKLnaWuRfs+yyrOGB8L5mxi
        xSwS/ymgMSvXIaEM6obTzv6nbzK09BurqsXxBrl+hyZb0g9LKbGEJXDMmJf6Pvt8
        cuqNYTMf/N3BMS8dsJHwQsSKl8BeP2mTQDmCBOpO5nO82dMa
        */
    }
}
