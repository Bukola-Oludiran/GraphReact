class np:
    """What these tests use of numpy, where there is no numpy.

    The tests ask whether a value is an array, and whether two values
    are close. With no numpy no value is an array. Two numbers are close
    as numpy has it: when they are equal, or when neither is infinite
    and `|out - exp| <= atol + rtol * |exp|`. Two lists or tuples are
    close when they are as long as each other and close item by item.
    Nothing else is close. Where numpy would stretch one number over a
    list, or refuse a list whose rows differ in length, this does not.
    """

    ndarray = ()
    float64 = float32 = None

    @staticmethod
    def allclose(out, exp, rtol=1e-05, atol=1e-08):
        rows = (list, tuple)
        if isinstance(out, rows) and isinstance(exp, rows):
            return len(out) == len(exp) and all(
                np.allclose(one, other, rtol, atol) for one, other in zip(out, exp)
            )
        numbers = (bool, int, float, complex)
        if not (isinstance(out, numbers) and isinstance(exp, numbers)):
            return False
        if out == exp:
            return True
        infinite = float("inf")
        try:
            if abs(out) == infinite or abs(exp) == infinite:
                return False
            return abs(out - exp) <= atol + rtol * abs(exp)
        except OverflowError:
            return False
from math import inf

def is_floats(x) -> bool:
    # check if it is float; List[float]; Tuple[float]
    if isinstance(x, float):
        return True
    if isinstance(x, (list, tuple)):
        return all(isinstance(i, float) for i in x)
    if isinstance(x, np.ndarray):
        return x.dtype == np.float64 or x.dtype == np.float32
    return False


def assertion(out, exp, atol):
    if atol == 0 and is_floats(exp):
        atol = 1e-6
    if out != exp and atol != 0:
        assert np.allclose(out, exp, rtol=1e-07, atol=atol)
    else:
        assert out == exp, f"out: {out}, exp: {exp}"


inputs = [[0], [5], [17], [1], [2], [8], [128], [1000000], [342788], [567990], [999999999999], [987654321098], [1000000000000], [1234567890123], [987654321], [40], [342789], [False], [41], [1000000000001], [1000001], [True], [987654320], [10], [129], [95], [39], [9], [38], [342790], [94], [987654322], [987654321097], [999999999998], [1000000000002], [1000002], [127], [1234567890122], [987654323], [1000003], [55], [52], [56], [567989], [1000000000003], [1000000000004], [567987], [1000004], [567986], [999999999997], [1234567890124], [1000005], [342787], [7], [11], [54], [999999], [96], [567985], [1234567890125], [6], [57], [987654321095], [342791], [93], [999998], [1000006], [342786], [92], [33], [97], [1234567890126], [36], [987654321096], [37], [53], [35], [1000007], [12], [1000000000005], [987654319], [999999999996], [3], [130], [22], [567988], [987654318], [100], [98], [1000000000006], [131], [67], [132], [987654317], [42], [101], [987654321094], [77], [4], [567991], [342792], [987654321099], [1234567890121], [99], [58], [1000000000007], [342785], [1000000000008], [51], [50], [1000000000009], [133], [21]]
results = [1, 8, 32, 1, 2, 8, 128, 1048576, 524288, 1048576, 1099511627776, 1099511627776, 1099511627776, 2199023255552, 1073741824, 64, 524288, 1, 64, 1099511627776, 1048576, True, 1073741824, 16, 256, 128, 64, 16, 64, 524288, 128, 1073741824, 1099511627776, 1099511627776, 1099511627776, 1048576, 128, 2199023255552, 1073741824, 1048576, 64, 64, 64, 1048576, 1099511627776, 1099511627776, 1048576, 1048576, 1048576, 1099511627776, 2199023255552, 1048576, 524288, 8, 16, 64, 1048576, 128, 1048576, 2199023255552, 8, 64, 1099511627776, 524288, 128, 1048576, 1048576, 524288, 128, 64, 128, 2199023255552, 64, 1099511627776, 64, 64, 64, 1048576, 16, 1099511627776, 1073741824, 1099511627776, 4, 256, 32, 1048576, 1073741824, 128, 128, 1099511627776, 256, 128, 256, 1073741824, 64, 128, 1099511627776, 128, 4, 1048576, 524288, 1099511627776, 2199023255552, 128, 64, 1099511627776, 524288, 1099511627776, 64, 64, 1099511627776, 256, 32]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(next_power_of_2(*inp), exp, 0)
