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


inputs = [[[10, 20, 1, 45, 99]], [[1, 2, 3]], [[45, 46, 50, 60]], [[10]], [[10, 10, 10]], [[10, 9, 10]], [[10, 9, 10, 9]], [[10, 10, 10, 10]], [[10, 9, 10, 10]], [[10, 10]], [[10, 10, 10, 9]], [[10, 10, 10, 9, 10]], [[10, 9, 10, 10, 10]], [[9, 10]], [[10, 9, 9, 10]], [[10, 10, 10, 10, 9]], [[10, 10, 10, 9, 10, 10]], [[9, 10, 10, 10, 10]], [[10, 9, 9]], [[10, 10, 9, 10, 9]], [[9, 10, 10]], [[11, 10, 9, 10, 9, 10]], [[10, 9, 10, 9, 9]], [[11, 10, 10]], [[9, 9, 10, 10]], [[10, 11, 10, 9]], [[10, 9, 9, 10, 9]], [[11, 10, 9, 10, 10, 10, 10, 10]], [[9, 10, 10, 9, 10]], [[9, 10, 10, 10, 9, 10, 10]], [[10, 9, 9, 9]], [[9, 10, 10, 10]], [[11, 10, 10, 9]], [[10, 10, 9, 10]], [[9, 9, 10]], [[9, 10, 9, 9, 10]], [[11, 11, 10, 10, 9]], [[10, 10, 8, 10, 9, 10]], [[8, 9, 10, 10, 9]], [[8, 10, 10]], [[10, 9, 8, 9, 10, 9]], [[8, 10]], [[10, 9, 9, 10, 9, 10]], [[11, 10, 10, 8, 9]], [[11, 11, 10, 10, 10, 9]], [[11, 11, 10, 10, 9, 10]], [[10, 10, 10, 11, 10, 10]], [[11]], [[12, 8, 11, 10]], [[10, 9, 10, 8, 10]], [[10, 10, 8, 10, 9, 10, 10]], [[9, 10, 9, 9, 10, 9, 9]], [[10, 9, 8, 9, 10]], [[11, 11, 10, 10, 10, 10]], [[9, 10, 10, 9, 8, 10]], [[8, 10, 9]], [[7, 8, 10]], [[8]], [[10, 10, 10, 8, 10, 9, 10, 10]], [[11, 10, 10, 10, 8, 10, 9, 10, 10]], [[11, 10, 10, 8]], [[11, 11, 10, 10, 11, 10, 9]], [[11, 11, 10, 10, 11, 10, 8]], [[10, 9, 8, 10]], [[10, 7, 9, 10]], [[11, 10, 10, 11, 9]], [[10, 10, 10, 11, 9, 10]], [[9, 10, 9, 9, 9, 10, 8, 9]], [[9, 10, 9, 9]], [[9, 10, 10, 9]], [[11, 8, 10, 10]], [[9, 10, 9, 8, 9, 10, 9]], [[11, 9, 10, 9, 10, 10, 9, 10]], [[11, 10, 10, 10, 8, 10, 11, 9, 10, 10]], [[11, 9, 9]], [[9, 9, 9, 10, 10, 9]], [[11, 9, 10, 10, 10, 9]], [[11, 10, 10, 11, 9, 10]], [[10, 10, 11, 10, 10]], [[9, 12, 10]], [[10, 9, 10, 10, 9]], [[11, 8, 10, 11, 10]], [[11, 10, 8, 9, 10]], [[12, 12, 8, 11, 10]], [[11, 10, 10, 10, 8, 10, 11, 8, 9, 10, 10, 10]], [[10, 9, 10, 9, 10]], [[11, 10, 7, 8]], [[7, 9, 10, 9, 10, 9, 10]], [[9, 10, 10, 10, 9, 10]], [[10, 10, 10, 9, 10, 10, 10, 10]], [[9, 10, 9, 9, 10, 9, 9, 10]], [[11, 11, 10, 10, 9, 9]], [[11, 9, 10]], [[9, 11, 9, 9, 10, 9, 9]], [[11, 11, 10, 10, 11, 10, 10]], [[10, 9, 9, 8, 9]], [[10, 9, 10, 10, 10, 10, 10]], [[11, 10, 9]], [[12, 12, 8, 11, 10, 12]], [[10, 9, 8, 9, 11, 10]], [[10, 7, 9]], [[10, 12, 9, 10, 9]], [[-115.40386094393058, 13.801990543244983, -90.4732800288427, -75.81228356592653]], [[7, 7, 8, 10]]]
results = [1, 1, 45, 10, 10, 9, 9, 10, 9, 10, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 10, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 8, 8, 8, 8, 8, 9, 8, 9, 9, 10, 11, 8, 8, 8, 9, 8, 10, 8, 8, 7, 8, 8, 8, 8, 9, 8, 8, 7, 9, 9, 8, 9, 9, 8, 8, 9, 8, 9, 9, 9, 9, 10, 9, 9, 8, 8, 8, 8, 9, 7, 7, 9, 9, 9, 9, 9, 9, 10, 8, 9, 9, 8, 8, 7, 9, -115.40386094393058, 7]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(smallest_num(*inp), exp, 0)
