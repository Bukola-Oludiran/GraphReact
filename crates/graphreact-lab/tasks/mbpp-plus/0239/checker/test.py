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


inputs = [[10, 4], [5, 2], [16, 3], [100, 10], [50, 5], [20, 8], [200, 6], [20, 20], [199, 6], [49, 6], [5, 6], [200, 100], [5, 5], [49, 49], [49, 50], [199, 20], [50, 6], [50, 49], [199, 8], [10, 8], [49, 5], [20, 5], [49, 20], [7, 6], [20, 10], [8, 200], [8, 5], [11, 10], [200, 200], [6, 6], [50, 50], [49, 199], [199, 199], [5, 20], [11, 7], [11, 12], [200, 20], [50, 201], [9, 8], [100, 100], [8, 10], [100, 6], [200, 50], [198, 100], [10, 10], [8, 9], [9, 9], [12, 11], [51, 6], [20, 6], [8, 8], [201, 50], [9, 10], [10, 9], [9, 6], [49, 200], [201, 201], [20, 21], [6, 201], [202, 202], [21, 21], [20, 200], [200, 202], [198, 20], [5, 100], [21, 12], [7, 8], [198, 101], [8, 6], [198, 198], [9, 50], [198, 199], [8, 51], [10, 5], [51, 21], [199, 101], [4, 50], [50, 198], [13, 13], [52, 51], [8, 7], [5, 9], [7, 101], [202, 7], [6, 7], [49, 7], [201, 52], [12, 7], [12, 8], [51, 202], [12, 12], [7, 7], [100, 101], [13, 12], [201, 200], [6, 200], [202, 9], [202, 12], [12, 9], [199, 50], [9, 201], [101, 100], [9, 51], [13, 100], [202, 52], [5, 50], [20, 51]]
results = [4, 6, 84, 0, 2264, 0, 2598596, 0, 2519482, 238, 0, 0, 0, 0, 0, 0, 284, 0, 42774, 0, 2028, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 35484, 0, 0, 0, 0, 0, 0, 330, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1015208, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(get_total_number_of_sequences(*inp), exp, 0)
