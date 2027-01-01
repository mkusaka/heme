"""Synthetic accounting controls; do not claim actual compiler verification."""
import copy,unittest
from merge_r3b_capture import independent_coverage,COVERAGE,UNVERIFIED
H='a'*64
class SpecialAccountingControls(unittest.TestCase):
    def ordinary(self):
        return {'status':'checked_plain','reason':'checked_plain','r1_checked_unit_sha256':H}, {
            'producer_status':'checked_plain','producer_reason':'checked_plain',
            'pack_boundary':{'old_prefix_preserved':True,'old_r1_appended_suffix_exact_reconstructed':True,
              'actual_old_checked_unit_prefix_sha256':H,'new_r3b_suffix_exact_reconstructed':True,'new_r3b_suffix_refusal':None},
            'old_independent_proof_preserved':True,'old_actual_packed_graph_revalidated':{'all_raw_ops_places_uses_transfers_bound':True},
            'independent_special_proof':None,'independent_special_refusal':None}
    def special(self):
        r,c=self.ordinary();r.update(status='checked_lifted',reason='checked_lifted',
            lifted_proof={'conversion_eligibility':'proof_only'})
        c.update(producer_status='checked_lifted',producer_reason='checked_lifted',old_independent_proof_preserved=False,
            old_actual_packed_graph_revalidated=None,independent_special_proof={'actual_parent':True})
        return r,c
    def test_ordinary_exact(self):
        self.assertEqual(independent_coverage(*self.ordinary()),COVERAGE['checked_plain'])
    def test_ordinary_prior_refusal_stays_unverified(self):
        r,c=self.ordinary();c['old_independent_proof_preserved']=False
        self.assertEqual(independent_coverage(r,c),UNVERIFIED)
    def test_special_exact(self):
        self.assertEqual(independent_coverage(*self.special()),COVERAGE['checked_lifted'])
    def test_special_refusal_stays_unverified(self):
        r,c=self.special();c.update(independent_special_proof=None,independent_special_refusal='unsupported closure')
        self.assertEqual(independent_coverage(r,c),UNVERIFIED)
    def test_unverified_suffix_never_counts(self):
        r,c=self.special();c['pack_boundary']['new_r3b_suffix_exact_reconstructed']=False
        with self.assertRaises(ValueError):independent_coverage(r,c)
    def test_original_prefix_tamper_refused(self):
        r,c=self.special();r['r1_checked_unit_sha256']='b'*64
        with self.assertRaises(ValueError):independent_coverage(r,c)
    def test_special_not_rust_eligibility(self):
        r,c=self.special();r['lifted_proof']['conversion_eligibility']='rust_ready'
        with self.assertRaises(ValueError):independent_coverage(r,c)
    def test_no_ordinary_to_special_relabel(self):
        r,c=self.ordinary();c['independent_special_proof']={'invented':1}
        with self.assertRaises(ValueError):independent_coverage(r,c)
    def test_ordinary_graph_must_be_checked(self):
        r,c=self.ordinary();c['old_actual_packed_graph_revalidated']={}
        with self.assertRaises((ValueError,KeyError)):independent_coverage(r,c)
    def test_special_status_reason_tamper(self):
        r,c=self.special();r['reason']='other'
        with self.assertRaises(ValueError):independent_coverage(r,c)
if __name__=='__main__':unittest.main()
