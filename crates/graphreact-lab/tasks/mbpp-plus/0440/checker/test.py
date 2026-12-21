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


inputs = [['clearly!! we can see the sky'], ['seriously!! there are many roses'], ['unfortunately!! sita is going to home'], ['heavily and quickly we ran down the steep hill'], ['they swiftly and silently tiptoed through the dark room'], ['quickly and quietly, the bird flew away'], ['flew'], ['they swiftly and silentlywe tiptoed through the dark room'], ['swiftly'], ['dhillrk'], ['quicklthey flew away'], ['they swiftly and silentlywe tiptoede through the dark room'], ['and'], ['they'], ['dark'], ['awaquicklyy'], ['ran'], ['andran'], ['they swiftly and silently tiptoed thr ough the dark room'], ['ttiptoed'], ['they swiftly and silentlywe tiptoede through the dark om'], ['ann'], ['ythey'], ['dhilllrk'], ['they swiftly and silentlywe dtiptoede through the dark om'], ['darkran'], ['yththey swiftly and silently tiptoed through the dark roomey'], ['they swiftly and silently tiptoedd through the dark room'], ['dhillhrdtiptoedek'], ['aran'], ['awaquickalyy'], ['silentlywe'], ['tsilentyhey'], ['annthey'], ['quietly,'], ['awfayfle'], ['tthey swiftly and silently tiptoed through the dark roomheey'], ['fswiftlylew'], ['dathey swiftly and silentlywe tiptoede through the dark roomrk'], ['they swiftly and silentlywe tiptoed th rough the dark room'], ['roomey'], ['they sdhilllrkwiftly and silentlywe tiptoede through the dark room'], ['awfsilentlyayfle'], ['yt'], ['they roomswiftly and silentlywe dtiptoede through the dark om'], ['hj'], ['dathey swiftly and silentlywe tiptoede thandranrk'], ['awefsilentlyayfle'], ['they swiftly and sittiptoedlentlywe tiptoed th rough the dark room'], ['room'], ['awilentlyayfle'], ['ough'], ['bird'], ['they swiftly and sittiptoedlentlywe h rough the dark r'], ['they swiftly and sittiptoedlentlywe tiptoed th rthroughough the dark room'], ['roomrk'], ['dtiptoede'], ['away'], ['heavily'], ['awfsilentlyale'], ['dhillhrdtiptoed'], ['quroom flew away'], ['dathey swiftly and silentlywe tndranrk'], ['thesdhilllrkwiftlyy swiftly and silentlywe tiptoede through the dark om'], ['dathey swiftly and silentlywe tiyt'], ['quickly and quietldtiptoedey, the bird flew away'], ['quickly anrand quietly, the bird flew away'], ['dhililrk'], ['darak'], ['thesdhilllrkwiftlyy'], ['rdathey swiftly and silentlywe tndranrkugh'], ['quickly anhe bird flew away'], ['fswiftlysilentlywellew'], ['theyfswiftlysilentlywellewy and silentlywe dtiptoede through the dark om'], ['quietheavilyly,'], ['htthey swiftly and silently tiptoed through the dark roomheeyj'], ['they swiftly and silentlywe tiptoed th rough ethe dsdhilllrkwiftlyark room'], ['quicklydehillhrdtiptoed'], ['oroweomrk'], ['dhk'], ['tiptoedthandranrkd'], ['sOlS'], ['dand silentlywfe tndranrk'], ['they swiftly and sittiptoedlentlywe tiptoed th rough tdhde dark room'], ['quickly and quietldtiptoedey, the bird flroomheeyew away'], ['they swiftly and silroomentlywe tiptoede through the dark room'], ['thesdquroom flew awayitlyy'], ['thesdhtlyy'], ['they swiftly and silroomentlywe tiptoede through the dark rooom'], ['awfafle'], ['tiptoed'], ['dathey swiftly and silentlywesilesntly tndranrk'], ['BesPtviFH'], ['awaquiyckalyy'], ['anhe'], ['fswiftlysilentlywe'], ['tsdhilllrkwiftlytiptoed'], ['thr'], ['theyfswiftlysilentlywellewy and silentlywe dtiptoede throrugh the dark om'], ['fleww'], [''], ['they swiftly and silentlyy tiptoed through the dark room'], ['arran'], ['othey swiftly and silroomentlywe tiptoede through the dark roomughh'], ['t'], ['BeFsPtviFFH']]
results = [(0, 7, 'clearly'), (0, 9, 'seriously'), (0, 13, 'unfortunately'), (0, 7, 'heavily'), (5, 12, 'swiftly'), (0, 7, 'quickly'), None, (5, 12, 'swiftly'), (0, 7, 'swiftly'), None, None, (5, 12, 'swiftly'), None, None, None, (0, 10, 'awaquickly'), None, None, (5, 12, 'swiftly'), None, (5, 12, 'swiftly'), None, None, None, (5, 12, 'swiftly'), None, (8, 15, 'swiftly'), (5, 12, 'swiftly'), None, None, (0, 11, 'awaquickaly'), (0, 8, 'silently'), None, None, (0, 7, 'quietly'), None, (6, 13, 'swiftly'), (0, 8, 'fswiftly'), (7, 14, 'swiftly'), (5, 12, 'swiftly'), None, (5, 20, 'sdhilllrkwiftly'), (0, 11, 'awfsilently'), None, (5, 16, 'roomswiftly'), None, (7, 14, 'swiftly'), (0, 12, 'awefsilently'), (5, 12, 'swiftly'), None, (0, 9, 'awilently'), None, None, (5, 12, 'swiftly'), (5, 12, 'swiftly'), None, None, None, (0, 7, 'heavily'), (0, 11, 'awfsilently'), None, None, (7, 14, 'swiftly'), (0, 18, 'thesdhilllrkwiftly'), (7, 14, 'swiftly'), (0, 7, 'quickly'), (0, 7, 'quickly'), None, None, (0, 18, 'thesdhilllrkwiftly'), (8, 15, 'swiftly'), (0, 7, 'quickly'), (0, 16, 'fswiftlysilently'), (0, 20, 'theyfswiftlysilently'), (0, 14, 'quietheavilyly'), (7, 14, 'swiftly'), (5, 12, 'swiftly'), (0, 7, 'quickly'), None, None, None, None, (5, 13, 'silently'), (5, 12, 'swiftly'), (0, 7, 'quickly'), (5, 12, 'swiftly'), (17, 25, 'awayitly'), (0, 9, 'thesdhtly'), (5, 12, 'swiftly'), None, None, (7, 14, 'swiftly'), None, (0, 12, 'awaquiyckaly'), None, (0, 16, 'fswiftlysilently'), (0, 16, 'tsdhilllrkwiftly'), None, (0, 20, 'theyfswiftlysilently'), None, None, (5, 12, 'swiftly'), None, (6, 13, 'swiftly'), None, None]
for i, (inp, exp) in enumerate(zip(inputs, results)):
    assertion(find_adverb_position(*inp), exp, 0)
