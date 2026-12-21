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


inputs = [[12345], [1212112], [1212], [12345678901234567890], [98765432109876543210], [-1212], [-12345], [-12345678901234567890], [987654321098765432109876543210], [-123456789012345678901234567890], [123456789012345678901234567890], [-987654321098765432109876543210], [9876543210987654321098765432110], [9876543210987654321098765432101], [-9876543210987654321098765432110], [-9876543210987654321098765432101], [-1000], [1001], [0], [-65], [1002], [-12345678901234567889], [True], [-56], [98765432109876543209], [9876543210987654321098765432102], [-64], [-9876543210987654321098765432100], [-12344], [-63], [987654321098765432109876543211], [False], [-999], [98765432109876543211], [-57], [-66], [-55], [-123456789012345678901234567891], [-987654321098765432109876543211], [123456789012345678901234567891], [-67], [-39], [61], [987654321098765432109876543209], [-12343], [987654321098765432109876543208], [-54], [-58], [987654321098765432109876543212], [9876543210987654321098765432103], [-12345678901234567891], [-62], [-9876543210987654321098765432111], [-12345678901234567888], [12345678901234567891], [12345678901234567892], [1], [987654321098765432109876543214], [98765432109876543212], [-9876543210987654321098765432102], [-9876543210987654321098765432099], [81], [987654321098765432109876543213], [9876543210987654321098765432105], [-9876543210987654321098765432112], [123456789012345678901234567889], [9876543210987654321098765432104], [-59], [-61], [-9876543210987654321098765432098], [-1213], [96], [1000], [98765432109876543208], [12345678901234567889], [-123456789012345678901234567892], [-38], [-987654321098765432109876543208], [-123456789012345678901234567893], [-987654321098765432109876543212], [12345678901234567893], [999], [-60], [987654321098765432109876543215], [-40], [-53], [100], [82], [-12346], [80], [-52], [-78], [-123456789012345678901234567889], [-12342], [60], [-68], [9876543210987654321098765432100], [-9876543210987654321098765432113], [-123456789012345678901234567888], [1003], [47], [79], [59], [9876543210987654321098765432108], [36], [37], [9876543210987654321098765432107], [2], [12345678901234567894], [98765432109876543213], [-12347], [-1211], [-88], [1004], [98765432109876543214], [-51], [-998], [-50], [-9876543210987654321098765432109]]
results = [False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, True, False, False, True, False, False, True, False, False, False, False, False, False, True, False, False, False, True, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, False, False, False, False, False, False, False, True, False, False, False, False, False, True, False, False, False, False, False, False]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(is_Diff(*inp), exp, 0)
